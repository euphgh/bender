// Copyright (c) 2024 ETH Zurich
// Michael Rogenmoser <michaero@iis.ee.ethz.ch>

use std;
use std::path::Path;

use miette::{Context as _, IntoDiagnostic as _};

use crate::Result;
use crate::config::{Locked, LockedPackage, LockedSource, PrefixPaths};

/// Read a lock file.
pub fn read_lockfile(path: &Path, root_dir: &Path) -> Result<Locked> {
    log::debug!("reading lockfile {:?}", path);
    use std::fs::File;
    let file = File::open(path)
        .into_diagnostic()
        .wrap_err_with(|| format!("Cannot open lockfile {:?}.", path))?;
    let locked_loaded: Result<Locked> = serde_yaml_ng::from_reader(file)
        .into_diagnostic()
        .wrap_err_with(|| format!("Syntax error in lockfile {:?}.", path));
    // Make relative paths absolute
    Ok(Locked {
        packages: locked_loaded?
            .packages
            .iter()
            .map(|pack| {
                Ok(if let LockedSource::Path(path) = &pack.1.source {
                    (
                        pack.0.clone(),
                        LockedPackage {
                            source: LockedSource::Path(if path.is_relative() {
                                path.clone().prefix_paths(root_dir)?
                            } else {
                                path.clone()
                            }),
                            ..pack.1.clone()
                        },
                    )
                } else {
                    (pack.0.clone(), pack.1.clone())
                })
            })
            .collect::<Result<_>>()?,
    })
}

/// Write a lock file.
pub fn write_lockfile(locked: &Locked, path: &Path, root_dir: &Path) -> Result<()> {
    log::debug!("writing lockfile {:?}", path);
    crate::content_revision::lock::validate_revisions(locked)?;
    // Adapt paths within main repo to be relative
    let adapted_locked = Locked {
        packages: locked
            .packages
            .iter()
            .map(|pack| {
                if let LockedSource::Path(path) = &pack.1.source {
                    (
                        pack.0.clone(),
                        LockedPackage {
                            source: LockedSource::Path(
                                path.strip_prefix(root_dir).unwrap_or(path).to_path_buf(),
                            ),
                            ..pack.1.clone()
                        },
                    )
                } else {
                    (pack.0.clone(), pack.1.clone())
                }
            })
            .collect(),
    };

    let bytes = serde_yaml_ng::to_string(&adapted_locked).into_diagnostic()?;
    // An identical result is a read-only no-op; no writer lock is needed.
    if std::fs::read(path).is_ok_and(|existing| existing == bytes.as_bytes()) {
        return Ok(());
    }
    let runtime = tokio::runtime::Runtime::new().into_diagnostic()?;
    let _guard = runtime.block_on(
        crate::lock::FsLock::new(root_dir.join(".bender/locks/content-lockfile.lock"))
            .acquire_exclusive(),
    )?;
    atomic_write(path, bytes.as_bytes())
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    if let Ok(existing) = std::fs::read(path)
        && existing == bytes
    {
        return Ok(());
    }
    let mut temporary = tempfile::NamedTempFile::new_in(path.parent().unwrap())
        .into_diagnostic()
        .wrap_err("LockfileWriteError: creating temporary lockfile")?;
    temporary
        .write_all(bytes)
        .into_diagnostic()
        .wrap_err("LockfileWriteError: writing temporary lockfile")?;
    temporary
        .as_file()
        .sync_all()
        .into_diagnostic()
        .wrap_err("LockfileWriteError: syncing temporary lockfile")?;
    temporary
        .persist(path)
        .into_diagnostic()
        .wrap_err("LockfileWriteError: atomic replacement failed")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_is_deterministic_and_skips_identical_bytes() {
        crate::diagnostic::init_test_diagnostics();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("Bender.lock");
        let locked = Locked {
            packages: Default::default(),
        };
        std::fs::write(&path, "old").unwrap();
        write_lockfile(&locked, &path, root.path()).unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_lockfile(&locked, &path, root.path()).unwrap();
        assert_eq!(
            before,
            std::fs::metadata(&path).unwrap().modified().unwrap()
        );
        assert_eq!(bytes, std::fs::read(&path).unwrap());
    }
    #[test]
    fn invalid_path_revision_does_not_replace_existing_lock() {
        crate::diagnostic::init_test_diagnostics();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("Bender.lock");
        std::fs::write(&path, "old").unwrap();
        let locked = Locked {
            packages: [(
                "bad".into(),
                LockedPackage {
                    revision: Some("sha256:invalid".into()),
                    version: None,
                    source: LockedSource::Path(root.path().into()),
                    dependencies: Default::default(),
                },
            )]
            .into(),
        };
        assert!(write_lockfile(&locked, &path, root.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
    }
}

#[cfg(test)]
#[test]
fn failed_atomic_replacement_keeps_existing_destination() {
    crate::diagnostic::init_test_diagnostics();
    let root = tempfile::tempdir().unwrap();
    let destination = root.path().join("Bender.lock");
    std::fs::create_dir(&destination).unwrap();
    std::fs::write(destination.join("sentinel"), b"old").unwrap();
    assert!(atomic_write(&destination, b"new").is_err());
    assert_eq!(std::fs::read(destination.join("sentinel")).unwrap(), b"old");
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}
