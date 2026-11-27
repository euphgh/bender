//! Standalone, read-only package content identity. No resolver, session or Git access.
mod collect;
mod hash;
pub mod lock;
mod manifest;
mod path;
mod revision;
pub mod verify;

use miette::{Context, Diagnostic};
use std::{
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

use crate::Result;
use collect::collect_managed_files;
use hash::hash_managed_files;
pub use revision::{ContentRevision, HashAlgorithm, RevisionInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
/// One validated input, with a portable protocol path and a local read path.
pub struct ManagedFile {
    /// UTF-8 package-relative path, using `/` separators.
    pub relative_path: String,
    /// Filesystem location; never included in the encoded identity.
    pub absolute_path: PathBuf,
}

#[derive(Debug)]
/// A revision and its sorted, deduplicated input collection.
pub struct CalculatedRevision {
    pub revision: ContentRevision,
    pub files: Vec<ManagedFile>,
}

/// Calculate directly from the on-disk manifest, independent of dependency state.
pub fn calculate(package_root: &Path) -> Result<CalculatedRevision> {
    #[cfg(windows)]
    use dunce::canonicalize;
    #[cfg(not(windows))]
    use std::fs::canonicalize;
    let root = canonicalize(package_root).map_err(|source| RevisionError::SourceReadError {
        path: package_root.to_owned(),
        source,
    })?;
    calculate_inner(&root).wrap_err_with(|| {
        format!(
            "Calculating content revision of package at {}",
            root.display()
        )
    })
}

fn calculate_inner(root: &Path) -> Result<CalculatedRevision> {
    let manifest_path = root.join("Bender.yml");
    match fs::symlink_metadata(&manifest_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(RevisionError::ManifestNotFound(manifest_path).into());
        }
        _ => {}
    }
    let before = hash::stamp(&manifest_path)?;
    let bytes = fs::read(&manifest_path).map_err(|source| RevisionError::SourceReadError {
        path: manifest_path.clone(),
        source,
    })?;
    let (manifest, flists) = manifest::parse(root, &bytes)?;
    hash::check_stamp(&manifest_path, &before)?;
    let files = collect_managed_files(root, &manifest, &flists)?;
    let revision = hash_managed_files(&files)?;
    // Catch common changes during collection and hashing, including added headers.
    hash::check_stamp(&manifest_path, &before)?;
    let (manifest, flists) = manifest::parse(root, &bytes)?;
    if files != collect_managed_files(root, &manifest, &flists)? {
        return Err(RevisionError::ConcurrentModification(root.to_owned()).into());
    }
    Ok(CalculatedRevision { revision, files })
}

/// Calculate a standalone revision without exposing build-expanded source groups.
pub fn calculate_content_revision(root: &Path) -> Result<ContentRevision> {
    Ok(calculate(root)?.revision)
}

#[derive(Debug, Error, Diagnostic)]
pub enum RevisionError {
    #[error("ManifestNotFound: {0}")]
    #[diagnostic(code(content_revision::manifest_not_found))]
    ManifestNotFound(PathBuf),
    #[error("SourceFileNotFound: {0}")]
    #[diagnostic(code(content_revision::source_file_not_found))]
    SourceFileNotFound(PathBuf),
    #[error("IncludeDirNotFound: {0}")]
    #[diagnostic(code(content_revision::include_dir_not_found))]
    IncludeDirNotFound(PathBuf),
    #[error("PathOutsidePackage: {0}; declare package-relative managed paths")]
    #[diagnostic(code(content_revision::path_outside_package))]
    PathOutsidePackage(PathBuf),
    #[error("InvalidPathEncoding: {0:?}; protocol paths must be UTF-8")]
    #[diagnostic(code(content_revision::invalid_path_encoding))]
    InvalidPathEncoding(PathBuf),
    #[error("SymlinkNotSupported: {0}")]
    #[diagnostic(code(content_revision::symlink_not_supported))]
    SymlinkNotSupported(PathBuf),
    #[error("UnsupportedFileType: {0}; expected a regular file or include directory")]
    #[diagnostic(code(content_revision::unsupported_file_type))]
    UnsupportedFileType(PathBuf),
    #[error("OverlappingPackageContent: {0}; reference nested packages through dependencies")]
    #[diagnostic(code(content_revision::overlapping_package_content))]
    OverlappingPackageContent(PathBuf),
    #[error("ExcludedManagedPath: {0}; internal state cannot be explicitly managed")]
    #[diagnostic(code(content_revision::excluded_managed_path))]
    ExcludedManagedPath(PathBuf),
    #[error("AmbiguousPathCase: {0}; use one spelling per managed file")]
    #[diagnostic(code(content_revision::ambiguous_path_case))]
    AmbiguousPathCase(PathBuf),
    #[error("SourceReadError: {path}: {source}")]
    #[diagnostic(code(content_revision::source_read_error))]
    SourceReadError {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("DirectoryReadError: {path}: {reason}")]
    #[diagnostic(code(content_revision::directory_read_error))]
    DirectoryReadError { path: PathBuf, reason: String },
    #[error("ConcurrentModification: {0}; keep managed files stable while calculating")]
    #[diagnostic(code(content_revision::concurrent_modification))]
    ConcurrentModification(PathBuf),
    #[error("InvalidRevisionFormat: {0:?}; expected sha256-v1 followed by 64 lowercase hex digits")]
    #[diagnostic(code(content_revision::invalid_revision_format))]
    InvalidRevisionFormat(String),
    #[error("UnsupportedRevisionFormat: {0:?}; only sha256-v1 is supported")]
    #[diagnostic(code(content_revision::unsupported_revision_format))]
    UnsupportedRevisionFormat(String),
}

#[cfg(test)]
mod tests;
