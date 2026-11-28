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

/// Compare source identities without interpreting a content digest as a Git hash.
pub fn same_source(a: &LockedSource, b: &LockedSource) -> bool {
    match (a, b) {
        (LockedSource::Path(a), LockedSource::Path(b)) => a == b,
        (LockedSource::Git(a), LockedSource::Git(b)) => a == b,
        (LockedSource::Registry(a), LockedSource::Registry(b)) => a == b,
        _ => false,
    }
}

/// Apply the resolver's existing authorization set to the final candidate graph.
pub fn prepare_update(
    candidate: &mut Locked,
    existing: Option<&Locked>,
    keep_locked: &indexmap::IndexSet<&String>,
    root: &std::path::Path,
) -> Result<()> {
    use miette::Context;
    validate_revisions(candidate)?;
    validate_graph(candidate)?;
    if let Some(old) = existing {
        validate_revisions(old)?;
    }
    let mut mismatches = Vec::new();
    for (name, package) in &mut candidate.packages {
        let previous = existing.and_then(|old| old.packages.get(name));
        if keep_locked.contains(name)
            && let Some(old) = previous
        {
            ensure!(
                same_source(&old.source, &package.source),
                "SourceMismatch: package {name} changed source outside the authorized update scope"
            );
        }
        let LockedSource::Path(path) = &package.source else {
            continue;
        };
        let actual = super::calculate_content_revision(path).wrap_err_with(|| {
            format!("Calculating path dependency {name} at {}", path.display())
        })?;
        package.version = None;
        if keep_locked.contains(name) {
            let old = previous.expect("keep_locked entries come from existing lock");
            package.revision = old.revision.clone();
            match old.revision.as_deref() {
                Some(expected) if expected != actual.to_string() => {
                    mismatches.push(format!(
                        "Package: {name}\nPath: {}\nExpected: {expected}\nActual: {actual}",
                        path.display()
                    ));
                }
                None => eprintln!(
                    "Warning [UNLOCKED_PATH]: package '{name}' has no content revision; preserved outside update scope"
                ),
                _ => {}
            }
        } else {
            package.revision = Some(actual.to_string());
        }
    }
    ensure!(
        mismatches.is_empty(),
        "RevisionMismatch [CONTENT_REVISION_MISMATCH]:\n{}\nLockfile: {}\nExpand the explicit update scope or run 'bender update'.",
        mismatches.join("\n"),
        root.join("Bender.lock").display()
    );
    Ok(())
}

/// Validate references and cycles before committing a candidate dependency graph.
pub fn validate_graph(locked: &Locked) -> Result<()> {
    fn visit<'a>(
        name: &'a str,
        locked: &'a Locked,
        active: &mut Vec<&'a str>,
        done: &mut std::collections::HashSet<&'a str>,
    ) -> Result<()> {
        if done.contains(name) {
            return Ok(());
        }
        ensure!(
            !active.contains(&name),
            "DependencyCycle: {} -> {name}",
            active.join(" -> ")
        );
        let package = locked
            .packages
            .get(name)
            .ok_or_else(|| crate::err!("Missing locked dependency {name}"))?;
        active.push(name);
        for dependency in &package.dependencies {
            visit(dependency, locked, active, done)?;
        }
        active.pop();
        done.insert(name);
        Ok(())
    }
    let mut done = std::collections::HashSet::new();
    for name in locked.packages.keys() {
        visit(name, locked, &mut Vec::new(), &mut done)?;
    }
    Ok(())
}

/// Materialize Git trees that own candidate Path packages before hashing them.
/// This is preparation for locking, even with update --no-checkout.
pub fn prepare_path_owners(sess: &crate::sess::Session, locked: &Locked) -> Result<()> {
    use crate::sess::{DependencySource, SessionIo};
    use miette::IntoDiagnostic;
    validate_graph(locked)?;
    sess.load_locked(locked)?;
    let owners: Vec<_> =
        locked
            .packages
            .iter()
            .filter_map(|(name, package)| {
                let LockedSource::Git(url) = &package.source else {
                    return None;
                };
                let base = sess.get_depsource_path(name, &DependencySource::Git(url.clone()));
                locked.packages.values().any(|p|
            matches!(&p.source, LockedSource::Path(path) if path.starts_with(&base)))
            .then_some(name)
            })
            .collect();
    if !owners.is_empty() {
        let runtime = tokio::runtime::Runtime::new().into_diagnostic()?;
        let io = SessionIo::new(sess);
        for name in owners {
            runtime.block_on(io.checkout(sess.dependency_with_name(name)?, false, &[]))?;
        }
    }
    Ok(())
}
