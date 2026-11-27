//! Query a package's standalone content identity.
use std::io::{self, Write};
use std::path::Path;

use clap::Args;
use miette::IntoDiagnostic;

use crate::{Result, content_revision};

/// Calculate the root package's content revision without resolving dependencies.
#[derive(Args, Debug)]
pub struct RevisionArgs {
    /// Accepted for workflow compatibility; revision always includes all targets.
    #[arg(short, long)]
    pub target: Vec<String>,
    /// List managed files in protocol order instead of the revision.
    #[arg(long)]
    pub files: bool,
    /// Strictly verify all dependencies before reporting the root identity.
    #[arg(long, conflicts_with = "files")]
    pub verify: bool,
}

/// Calculate the complete result before writing anything to stdout.
pub fn run(root: &Path, args: &RevisionArgs) -> Result<()> {
    let result = content_revision::calculate(root)?;
    let output = if args.files {
        result
            .files
            .iter()
            .map(|f| format!("{}\n", f.relative_path))
            .collect()
    } else {
        format!("{}\n", result.revision)
    };
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .into_diagnostic()
}
