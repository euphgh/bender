//! Source-aware lockfile validation and explicit content acceptance.
use super::ContentRevision;
use crate::{
    Result,
    config::{Locked, LockedSource},
    ensure,
};

/// Reject invalid revisions before any operation can overwrite or unlock them.
pub fn validate_revisions(locked: &Locked) -> Result<()> {
    use miette::Context;
    for (name, package) in &locked.packages {
        match &package.source {
            LockedSource::Path(_) => {
                if let Some(value) = &package.revision {
                    value
                        .parse::<ContentRevision>()
                        .wrap_err_with(|| format!("Invalid content revision for package {name}"))?;
                }
                ensure!(
                    package.version.is_none(),
                    "Path package {name} cannot have a version"
                );
            }
            LockedSource::Git(_) => {
                ensure!(
                    !package
                        .revision
                        .as_deref()
                        .is_some_and(|v| v.starts_with("sha256")),
                    "SourceMismatch: Git package {name} has a content revision"
                );
            }
            LockedSource::Registry(_) => {}
        }
    }
    Ok(())
}
