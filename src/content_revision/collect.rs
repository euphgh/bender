use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

use super::{ManagedFile, RevisionError, path};
use crate::{
    Result,
    config::{Manifest, SourceFile, Sources},
};

pub(super) fn collect_managed_files(
    root: &Path,
    manifest: &Manifest,
    flists: &[PathBuf],
) -> Result<Vec<ManagedFile>> {
    let mut collector = Collector {
        root,
        excluded: Vec::new(),
        files: BTreeMap::new(),
        #[cfg(windows)]
        spellings: BTreeMap::new(),
    };
    // Exclusions are lexical: internal workspace links must be pruned before
    // symlink checks. External checkout locations cannot be reached by a scan.
    for p in manifest
        .workspace
        .checkout_dir
        .iter()
        .chain(manifest.workspace.package_links.keys())
    {
        let p = if p.is_absolute() {
            p.clone()
        } else {
            root.join(p)
        };
        let mut normalized = PathBuf::new();
        for component in p.components() {
            match component {
                Component::ParentDir => {
                    normalized.pop();
                }
                Component::CurDir => {}
                other => normalized.push(other.as_os_str()),
            }
        }
        if normalized.starts_with(root) {
            collector.excluded.push(normalized);
        }
    }
    collector.file(&root.join("Bender.yml"))?;
    match fs::symlink_metadata(root.join("Bender.lock")) {
        Ok(_) => collector.file(&root.join("Bender.lock"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(RevisionError::SourceReadError {
                path: root.join("Bender.lock"),
                source,
            }
            .into());
        }
    }
    for flist in flists {
        collector.file(flist)?;
    }
    if let Some(sources) = &manifest.sources {
        collector.sources(sources)?;
    }
    for (_, dir) in &manifest.export_include_dirs {
        collector.include(dir)?;
    }
    Ok(collector.files.into_values().collect())
}

struct Collector<'a> {
    root: &'a Path,
    excluded: Vec<PathBuf>,
    files: BTreeMap<String, ManagedFile>,
    #[cfg(windows)]
    spellings: BTreeMap<String, String>,
}

impl Collector<'_> {
    fn excluded(&self, p: &Path) -> bool {
        p == self.root.join("Bender.local")
            || self.excluded.iter().any(|excluded| p.starts_with(excluded))
            || p.strip_prefix(self.root).is_ok_and(|rel| {
                rel.components()
                    .any(|part| part.as_os_str() == ".git" || part.as_os_str() == ".bender")
            })
    }

    fn file(&mut self, p: &Path) -> Result<()> {
        let p = path::normalize(self.root, p)?;
        if self.excluded(&p) {
            return Err(RevisionError::ExcludedManagedPath(p).into());
        }
        path::check_ownership(self.root, &p, false)?;
        let meta = fs::symlink_metadata(&p).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                RevisionError::SourceFileNotFound(p.clone())
            } else {
                RevisionError::SourceReadError {
                    path: p.clone(),
                    source,
                }
            }
        })?;
        if !meta.is_file() {
            return Err(RevisionError::UnsupportedFileType(p).into());
        }
        let relative_path = path::encoded_path(self.root, &p)?;
        #[cfg(windows)]
        {
            let spelling = self
                .spellings
                .entry(relative_path.to_lowercase())
                .or_insert_with(|| relative_path.clone());
            if *spelling != relative_path {
                return Err(RevisionError::AmbiguousPathCase(p).into());
            }
        }
        self.files.insert(
            relative_path.clone(),
            ManagedFile {
                relative_path,
                absolute_path: p,
            },
        );
        Ok(())
    }

    fn sources(&mut self, sources: &Sources) -> Result<()> {
        for file in &sources.files {
            match file {
                SourceFile::Group(group) => self.sources(group)?,
                SourceFile::File(p)
                | SourceFile::SvFile(p)
                | SourceFile::VerilogFile(p)
                | SourceFile::VhdlFile(p) => self.file(p)?,
            }
        }
        for (_, dir) in &sources.include_dirs {
            self.include(dir)?;
        }
        Ok(())
    }

    fn include(&mut self, dir: &Path) -> Result<()> {
        let dir = path::normalize(self.root, dir)?;
        if self.excluded(&dir) {
            return Err(RevisionError::ExcludedManagedPath(dir).into());
        }
        path::check_ownership(self.root, &dir, true)?;
        let meta = fs::symlink_metadata(&dir).map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                RevisionError::IncludeDirNotFound(dir.clone())
            } else {
                RevisionError::SourceReadError {
                    path: dir.clone(),
                    source,
                }
            }
        })?;
        if !meta.is_dir() {
            return Err(RevisionError::UnsupportedFileType(dir).into());
        }
        let mut walk = walkdir::WalkDir::new(&dir).follow_links(false).into_iter();
        while let Some(entry) = walk.next() {
            let entry = entry.map_err(|e| RevisionError::DirectoryReadError {
                path: dir.clone(),
                reason: e.to_string(),
            })?;
            let p = entry.path();
            if self.excluded(p) {
                if entry.file_type().is_dir() {
                    walk.skip_current_dir();
                }
                continue;
            }
            if entry.file_type().is_symlink() {
                return Err(RevisionError::SymlinkNotSupported(p.to_owned()).into());
            }
            if entry.file_type().is_dir() {
                if p != self.root {
                    match fs::symlink_metadata(p.join("Bender.yml")) {
                        Ok(_) => walk.skip_current_dir(),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(source) => {
                            return Err(RevisionError::SourceReadError {
                                path: p.join("Bender.yml"),
                                source,
                            }
                            .into());
                        }
                    }
                }
            } else {
                self.file(p)?;
            }
        }
        Ok(())
    }
}
