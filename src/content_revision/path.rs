use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use super::RevisionError;
use crate::Result;

/// Normalize component by component, checking links BEFORE eliminating `..`.
pub(super) fn normalize(root: &Path, path: &Path) -> Result<PathBuf> {
    let relative = if path.is_absolute() {
        path.strip_prefix(root)
            .map_err(|_| RevisionError::PathOutsidePackage(path.to_owned()))?
    } else {
        path
    };
    let mut result = root.to_owned();
    for component in relative.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => {
                result.push(part);
                match fs::symlink_metadata(&result) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return Err(RevisionError::SymlinkNotSupported(result).into());
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(source) => {
                        return Err(RevisionError::SourceReadError {
                            path: result,
                            source,
                        }
                        .into());
                    }
                }
            }
            Component::ParentDir if result != root => {
                result.pop();
            }
            _ => return Err(RevisionError::PathOutsidePackage(path.to_owned()).into()),
        }
    }
    Ok(result)
}

pub(super) fn encoded_path(root: &Path, path: &Path) -> Result<String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| RevisionError::PathOutsidePackage(path.to_owned()))?;
    let mut parts = Vec::new();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(RevisionError::PathOutsidePackage(path.to_owned()).into());
        };
        let part = part
            .to_str()
            .ok_or_else(|| RevisionError::InvalidPathEncoding(path.to_owned()))?;
        parts.push(part);
    }
    Ok(parts.join("/"))
}

pub(super) fn check_ownership(root: &Path, path: &Path, directory: bool) -> Result<()> {
    let mut current = if directory { Some(path) } else { path.parent() };
    while let Some(dir) = current {
        if dir == root {
            break;
        }
        match fs::symlink_metadata(dir.join("Bender.yml")) {
            Ok(_) => return Err(RevisionError::OverlappingPackageContent(path.to_owned()).into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(RevisionError::SourceReadError {
                    path: dir.join("Bender.yml"),
                    source,
                }
                .into());
            }
        }
        current = dir.parent();
    }
    Ok(())
}
