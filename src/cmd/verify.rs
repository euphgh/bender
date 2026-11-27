//! Explicit read-only dependency verification.
use crate::content_revision::verify::{self, Mode, RevisionCache, Scope};
use crate::{Result, config::Locked, sess::Session};
use clap::Args;

/// Verify dependency contents against the existing lockfile without changing files.
#[derive(Args, Debug)]
pub struct VerifyArgs {
    /// Also reject unlocked dependencies, source overrides and dirty managed Git content.
    #[arg(long)]
    pub strict: bool,
}
/// Verify the complete locked dependency graph without preparing checkouts.
pub fn run(sess: &Session, locked: &Locked, strict: bool) -> Result<()> {
    let effective = verify::effective_lock(sess, locked)?;
    sess.load_locked(&effective)?;
    verify::verify(
        sess,
        locked,
        &effective,
        Scope::All,
        if strict { Mode::Strict } else { Mode::Normal },
        true,
        &mut RevisionCache::default(),
    )
}
