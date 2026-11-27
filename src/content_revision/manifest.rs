//! Reuse Bender's manifest types, environment substitution, globs and validation.
//! Preserve filelist inputs while reusing the ordinary Bender parser.
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic};

use super::{RevisionError, path};
use crate::Result;
use crate::config::{
    Manifest, PartialManifest, PartialSourceFile, PartialSources, PrefixPaths, Validate,
    ValidationContext,
};

pub(super) fn parse(root: &Path, bytes: &[u8]) -> Result<(Manifest, Vec<PathBuf>)> {
    let mut partial: PartialManifest = serde_yaml_ng::from_slice(bytes)
        .into_diagnostic()
        .wrap_err_with(|| format!("ManifestParseError: {}", root.join("Bender.yml").display()))?;
    let mut flists = Vec::new();
    if let Some(sources) = &mut partial.sources {
        prepare_sources(root, &mut sources.0, &mut flists)?;
    }
    if let Some(dirs) = &partial.export_include_dirs {
        for dir in dirs {
            check_declaration(root, &dir.0.dir)?;
        }
    }
    let mut manifest = partial
        .prefix_paths(root)?
        .validate(&ValidationContext {
            pre_output: true,
            ..Default::default()
        })
        .wrap_err_with(|| format!("ManifestParseError: {}", root.join("Bender.yml").display()))?;
    // Validate every filelist before opening it, including workspace exclusions,
    // ownership, links and special files. No build/session initialization.
    super::collect::collect_managed_files(root, &manifest, &flists)?;
    for file in &flists {
        let before = super::hash::stamp(file)?;
        let base = file.parent().unwrap();
        let group = crate::config::parse_external_flist(file, |value| {
            let expanded = crate::config::env_path_from_string(value)?;
            if expanded.is_absolute() {
                return Err(RevisionError::PathOutsidePackage(expanded).into());
            }
            path::normalize(root, &base.join(expanded))?;
            Ok(())
        })?;
        super::hash::check_stamp(file, &before)?;
        let sources = group.validate(&ValidationContext {
            pre_output: true,
            ..Default::default()
        })?;
        manifest
            .sources
            .as_mut()
            .expect("filelist has a source group")
            .files
            .push(sources);
    }
    Ok((manifest, flists))
}

fn check_declaration(root: &Path, value: &str) -> Result<()> {
    let expanded = crate::config::env_path_from_string(value)?;
    if expanded.is_absolute() {
        return Err(RevisionError::PathOutsidePackage(expanded).into());
    }
    // Check existing components, including those subsequently removed by `..`.
    path::normalize(root, &expanded)?;
    Ok(())
}

fn prepare_sources(
    root: &Path,
    group: &mut PartialSources,
    flists: &mut Vec<PathBuf>,
) -> Result<()> {
    for dir in group.include_dirs.iter().flatten() {
        check_declaration(root, &dir.0.dir)?;
    }
    for file in [&group.sv, &group.v, &group.vhd].into_iter().flatten() {
        check_declaration(root, file)?;
    }
    // Keep raw filelist paths for preflight validation and shared parsing.
    if let Some(declared) = group.external_flists.take() {
        if group.sv.is_some() || group.v.is_some() || group.vhd.is_some() {
            return Err(crate::err!("Do not mix typed sources with external_flists"));
        }
        for file in declared {
            check_declaration(root, &file)?;
            // A flist is a literal filename, not a source glob.
            flists.push(root.join(crate::config::env_path_from_string(&file)?));
        }
    }
    for file in group.files.iter_mut().flatten() {
        match file {
            PartialSourceFile::Group(nested) => prepare_sources(root, nested, flists)?,
            PartialSourceFile::File(file)
            | PartialSourceFile::SvFile(file)
            | PartialSourceFile::VerilogFile(file)
            | PartialSourceFile::VhdlFile(file) => check_declaration(root, file)?,
        }
    }
    Ok(())
}
