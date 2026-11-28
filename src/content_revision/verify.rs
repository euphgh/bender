//! Read-only verification. Command entry points choose scope and policy.
use super::{CalculatedRevision, ContentRevision, hash, lock};
use crate::{
    Result,
    config::{Locked, LockedSource},
    ensure,
    sess::{DependencySource, Session},
};
use miette::{Context, IntoDiagnostic};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, PartialEq, Eq)]
pub enum VerificationStatus {
    Match,
    Mismatch {
        expected: ContentRevision,
        actual: ContentRevision,
    },
    Unlocked,
    SourceMismatch,
}

/// Comparing identity never updates expected state.
pub fn compare(expected: Option<ContentRevision>, actual: ContentRevision) -> VerificationStatus {
    match expected {
        None => VerificationStatus::Unlocked,
        Some(expected) if expected == actual => VerificationStatus::Match,
        Some(expected) => VerificationStatus::Mismatch { expected, actual },
    }
}

#[derive(Clone, Copy)]
pub enum Mode {
    Normal,
    Strict,
}
pub enum Scope<'a> {
    All,
    Selected(&'a [String]),
}

/// A single command's cache. Never persisted, and never keyed by package name.
#[derive(Default)]
pub struct RevisionCache {
    entries: BTreeMap<PathBuf, (CalculatedRevision, Vec<hash::Stamp>)>,
}
impl RevisionCache {
    pub fn calculate(&mut self, root: &Path) -> Result<&CalculatedRevision> {
        #[cfg(windows)]
        use dunce::canonicalize;
        #[cfg(not(windows))]
        use std::fs::canonicalize;
        let root = canonicalize(root).into_diagnostic()?;
        if !self.entries.contains_key(&root) {
            log::debug!("content revision hash: {}", root.display());
            let value = super::calculate(&root)?;
            let stamps = value
                .files
                .iter()
                .map(|f| hash::stamp(&f.absolute_path))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            self.entries.insert(root.clone(), (value, stamps));
        }
        let (value, stamps) = &self.entries[&root];
        for (file, stamp) in value.files.iter().zip(stamps) {
            hash::check_stamp(&file.absolute_path, stamp)?;
        }
        // Check membership as well as existing files, without hashing contents again.
        let bytes = std::fs::read(root.join("Bender.yml")).into_diagnostic()?;
        let (manifest, flists) = super::manifest::parse(&root, &bytes)?;
        ensure!(
            value.files == super::collect::collect_managed_files(&root, &manifest, &flists)?,
            "ConcurrentModification: managed file membership changed at {}",
            root.display()
        );
        Ok(value)
    }
}

/// Derive effective sources from explicit local overrides without persisting them.
pub fn effective_lock(sess: &Session, locked: &Locked) -> Result<Locked> {
    let mut effective = Locked {
        packages: locked.packages.clone(),
    };
    let mut relocations = Vec::new();
    for (name, dependency) in &sess.config.overrides {
        let Some(package) = effective.packages.get_mut(name) else {
            continue;
        };
        let source = match DependencySource::from(dependency) {
            DependencySource::Path(path) => LockedSource::Path(path),
            DependencySource::Git(url) => LockedSource::Git(url),
            DependencySource::Registry => continue,
        };
        if lock::same_source(&package.source, &source) {
            continue;
        }
        if let LockedSource::Path(new) = &source {
            let old = match &package.source {
                LockedSource::Path(path) => path.clone(),
                LockedSource::Git(url) => {
                    sess.get_depsource_path(name, &DependencySource::Git(url.clone()))
                }
                _ => continue,
            };
            relocations.push((old, new.clone()));
            package.revision = None;
            package.version = None;
        }
        package.source = source;
    }
    relocations.sort_by_key(|(old, _)| std::cmp::Reverse(old.components().count()));
    for (name, package) in &mut effective.packages {
        if sess.config.overrides.contains_key(name) {
            continue;
        }
        if let LockedSource::Path(path) = &mut package.source {
            for (old, new) in &relocations {
                if let Ok(suffix) = path.strip_prefix(old) {
                    *path = new.join(suffix);
                    package.revision = None;
                    break;
                }
            }
        }
    }
    Ok(effective)
}

fn git_output(sess: &Session, root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new(&sess.config.git)
        .arg("--literal-pathspecs")
        .current_dir(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .into_diagnostic()?;
    ensure!(
        output.status.success(),
        "Git verification failed at {}: {}",
        root.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

/// Check selected dependencies before output. Explicit verification additionally
/// checks Git checkouts; ordinary consumers retain their existing Git workflow.
pub fn verify(
    sess: &Session,
    locked: &Locked,
    effective: &Locked,
    scope: Scope<'_>,
    mode: Mode,
    explicit: bool,
    cache: &mut RevisionCache,
) -> Result<()> {
    lock::validate_revisions(locked)?;
    lock::validate_graph(locked)?;
    let strict = matches!(mode, Mode::Strict);
    let names: Vec<String> = match scope {
        Scope::All => locked.packages.keys().cloned().collect(),
        Scope::Selected(names) => names.iter().map(|n| n.to_lowercase()).collect(),
    };
    for name in names {
        let expected = locked
            .packages
            .get(&name)
            .ok_or_else(|| crate::err!("Unknown dependency {name}"))?;
        let actual = effective
            .packages
            .get(&name)
            .ok_or_else(|| crate::err!("Missing dependency {name}"))?;
        if !lock::same_source(&expected.source, &actual.source) {
            ensure!(
                !strict,
                "SourceMismatch: package {name}: locked {:?}, effective {:?}",
                expected.source,
                actual.source
            );
            eprintln!(
                "Warning [SOURCE_MISMATCH]: package '{name}': locked {:?}, effective {:?}; strict verification rejects this override",
                expected.source, actual.source
            );
            // Do not compare Git hashes to content revisions, or content from
            // different sources. Still require an accessible effective package.
            let path = match &actual.source {
                LockedSource::Path(path) => path.clone(),
                LockedSource::Git(url) => {
                    sess.get_depsource_path(&name, &DependencySource::Git(url.clone()))
                }
                _ => continue,
            };
            ensure!(
                path.is_dir(),
                "Missing dependency {name} at {}",
                path.display()
            );
            continue;
        }
        match &actual.source {
            LockedSource::Path(path) => {
                let Some(value) = expected.revision.as_deref() else {
                    ensure!(
                        !strict,
                        "UnlockedPathDependency: package {name}; run 'bender update' to lock current content"
                    );
                    ensure!(
                        path.is_dir(),
                        "Missing path dependency {name}: {}",
                        path.display()
                    );
                    eprintln!(
                        "Warning [UNLOCKED_PATH]: package '{name}' has no content revision; run 'bender update' to lock current content"
                    );
                    continue;
                };
                let expected = value.parse::<ContentRevision>()?;
                let actual = cache
                    .calculate(path)
                    .wrap_err_with(|| format!("Checking package {name}"))?
                    .revision;
                if let VerificationStatus::Mismatch { expected, actual } =
                    compare(Some(expected), actual)
                {
                    return Err(crate::err!(
                        "RevisionMismatch [CONTENT_REVISION_MISMATCH]:\nPackage: {name}\nPath: {}\nExpected: {expected}\nActual: {actual}\nLockfile: {}\nRun 'bender update' in the authorized scope to accept current content.",
                        path.display(),
                        sess.root.join("Bender.lock").display()
                    ));
                }
            }
            LockedSource::Git(url) if explicit => {
                let path = sess.get_depsource_path(&name, &DependencySource::Git(url.clone()));
                ensure!(
                    path.join(".git").exists(),
                    "Missing Git checkout for {name} at {}",
                    path.display()
                );
                let head = git_output(sess, &path, &["rev-parse", "HEAD"])?;
                ensure!(
                    Some(String::from_utf8_lossy(&head).trim()) == expected.revision.as_deref(),
                    "GitRevisionMismatch: package {name} at {}",
                    path.display()
                );
                if strict {
                    check_committed_content(
                        sess,
                        &path,
                        expected.revision.as_deref().unwrap(),
                        cache,
                    )?;
                }
            }
            _ => {}
        }
    }
    let roots: Vec<_> = cache.entries.keys().cloned().collect();
    for root in roots {
        cache.calculate(&root)?;
    }
    Ok(())
}

/// Retain ordinary dependency preparation for Git-owned Path packages, limited
/// to the requested scope. This function is never called by explicit Verify.
pub fn prepare_consumption(sess: &Session, effective: &Locked, scope: &Scope<'_>) -> Result<()> {
    let selected = |name: &str| match scope {
        Scope::All => true,
        Scope::Selected(names) => names.iter().any(|n| n.eq_ignore_ascii_case(name)),
    };
    let owners: Vec<_> =
        effective
            .packages
            .iter()
            .filter_map(|(name, package)| {
                let LockedSource::Git(url) = &package.source else {
                    return None;
                };
                let base = sess.get_depsource_path(name, &DependencySource::Git(url.clone()));
                effective.packages.iter().any(|(name,p)| selected(name) &&
            matches!(&p.source, LockedSource::Path(path) if path.starts_with(&base)))
            .then_some(name)
            })
            .collect();
    if !owners.is_empty() {
        let runtime = tokio::runtime::Runtime::new().into_diagnostic()?;
        let io = crate::sess::SessionIo::new(sess);
        for name in owners {
            runtime.block_on(io.checkout(sess.dependency_with_name(name)?, false, &[]))?;
        }
    }
    Ok(())
}

/// Require the managed content of a Git tree (or its Path subpackage) to
/// correspond to the selected commit, including ignored generated inputs.
pub(crate) fn check_committed_content(
    sess: &Session,
    path: &Path,
    revision: &str,
    cache: &mut RevisionCache,
) -> Result<()> {
    let head = git_output(sess, path, &["rev-parse", "HEAD"])?;
    ensure!(
        String::from_utf8_lossy(&head).trim() == revision,
        "GitRevisionMismatch: target {} does not contain {revision}",
        path.display()
    );
    let managed = cache.calculate(path)?;
    for batch in managed.files.chunks(128) {
        let mut args = vec![
            "status",
            "--porcelain",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
            "--",
        ];
        args.extend(batch.iter().map(|file| file.relative_path.as_str()));
        ensure!(
            git_output(sess, path, &args)?.is_empty(),
            "DirtyGitDependency: uncommitted managed content at {}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_cache_reuses_content_and_detects_changes() {
        crate::diagnostic::init_test_diagnostics();
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("Bender.yml"),
            "package: { name: test }\nexport_include_dirs: [include]\n",
        )
        .unwrap();
        std::fs::create_dir(root.path().join("include")).unwrap();
        std::fs::write(root.path().join("include/header"), "original").unwrap();
        let mut cache = RevisionCache::default();
        let first = cache.calculate(root.path()).unwrap().revision;
        assert_eq!(first, cache.calculate(root.path()).unwrap().revision);
        assert_eq!(cache.entries.len(), 1);
        std::fs::write(root.path().join("include/new"), "added").unwrap();
        assert!(cache.calculate(root.path()).is_err());
        std::fs::remove_file(root.path().join("include/new")).unwrap();
        std::fs::write(root.path().join("include/header"), "changed content").unwrap();
        assert!(cache.calculate(root.path()).is_err());
    }
}
