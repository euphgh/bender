# Package Development

Bender makes it easy to develop multiple packages simultaneously. If you find yourself needing to modify a dependency, you don't have to manually manage local paths and Git remotes. Instead, you can use the `clone` and `snapshot` workflow.

## The Development Workflow

### 1. Clone the Dependency
Use the `clone` command to move a dependency from Bender's internal cache into a local directory where you can modify it:

```sh
bender clone <PKG_NAME>
```

By default, the package is checked out into a `working_dir` folder (you can change this with `--working-dir`). Bender automatically:
1.  Prepares a standalone Git working copy of the dependency in that folder.
2.  Adds a `path` override to your [`Bender.local`](../local.md) file.

Clone also explicitly writes `revision: null` for its target and relocated Path subdependencies in the root lockfile. Ordinary consumers warn and allow iteration; strict verification rejects these unlocked entries. Run an authorized `bender update <PKG_NAME>` to relock current contents (add `--recursive` to include its children). Subsequent edits to locked contents fail verification.

### 2. Modify and Commit
You can now work on the cloned package as if it were a normal Git repository. You can add files, fix bugs, and commit your changes within that directory.

### 3. Snapshot the State
Once you have committed changes in your cloned dependency and want to record that specific state (for sharing with others or for CI), use the `snapshot` command:

```sh
bender snapshot
```

Bender will:
1.  Select Path overrides inside the configured working directory; unrelated overrides are not snapshotted.
2.  Check the current Git commit hash of those local repositories.
3.  Update [`Bender.local`](../local.md) to use a `git` override with that specific `rev` (commit hash).
4.  Update [`Bender.lock`](../lockfile.md) with these Git revisions and content locks for affected Path subdependencies from the target checkout. Unrelated dependencies and child lockfiles are not updated.

**Why use Snapshot?**
The main benefit of a snapshot is portability. Because the lockfile is updated with the specific commit hashes, you can commit [`Bender.lock`](../lockfile.md) and share it with colleagues or run it in CI. Push the referenced commits to remotes accessible by those environments before sharing the lockfile. A local commit alone cannot make those revisions downloadable. Other independent Path dependencies still need their files supplied separately.

Before accepting an affected Path subdependency's identity, Snapshot requires its target Git checkout to be available and that package's managed files to match the selected commit. This prerequisite also applies without `--checkout`; dirty managed files in that target Path package are rejected.

Useful flags:
- `--working-dir <DIR>`: scan a different directory for local checkouts (defaults to `working_dir`, matching `bender clone`'s default).
- `--no-skip`: do not skip dirty development repositories (normally skipped with `W25`, regardless of `--checkout`). This selects their Git HEAD; it does not capture uncommitted edits or bypass target-content checks.
- `--checkout`: after writing the lockfile, also check out the resolved revisions into the configured `checkout_dir` (if any).
- `--force`: combined with `--checkout`, overwrite an existing custom `checkout_dir`. Use with care, as this can discard local work. It affects final checkout and does not bypass Snapshot preflight checks.

Preflight failures preserve the old lock and do not commit the proposed local version-selection state. A later failure after lock replacement retains the new lock; there is no cross-resource rollback. `frozen: true` rejects Clone, Snapshot, and Update.

## Finalizing Changes

Once your changes are stable and you are ready to "release" them:

1.  **Tag the Dependency:** Push your changes to the remote repository and create a new version tag (e.g., `v1.2.2`).
2.  **Update Manifest:** Update the version requirement in your [`Bender.yml`](../manifest.md) to include the new version.
3.  **Clean Up:** Remove the local overrides from your [`Bender.local`](../local.md) file.
4.  **Resolve:** Run `bender update` to re-resolve the dependency tree and update [`Bender.lock`](../lockfile.md) to point to the new official version.
