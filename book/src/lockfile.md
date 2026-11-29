# Lockfile (`Bender.lock`)

The lockfile, named `Bender.lock`, is a machine-generated file that records the exact Git revisions and Path content revisions of dependencies in your project's tree.

## Why a Lockfile?

While [`Bender.yml`](./manifest.md) specifies your *intent* (e.g., "I need `common_cells` version 1.21.x"), the lockfile specifies the *reality* (e.g., "`common_cells` is version 1.21.5 at commit `a1b2c3d`").

The lockfile ensures:
- **Recorded Inputs:** Git commits identify retrievable revisions; Path content identities allow supplied files to be checked for changes.
- **CI Stability:** Your CI pipeline won't suddenly fail because a dependency released a new (but incompatible) version.
- **Speed:** Bender doesn't need to re-resolve the entire dependency tree if the lockfile is already present.

## How it Works

The main locking and consumption commands are:

- [`bender update`](./workflow/dependencies.md#updating-dependencies): Scans manifests, resolves constraints, and **updates** the `Bender.lock`.
- [`bender checkout`](./workflow/dependencies.md#checking-out-dependencies): Reads an existing `Bender.lock`, prepares Git checkouts, and checks Path contents; it cannot restore historical Path files.

[`clone` and `snapshot`](./workflow/package_dev.md) also write the lockfile within their development workflow scopes. Explicit `verify` requires an existing lockfile and never creates one.

## Structure of the Lockfile

The lockfile is written in YAML. For each package, it stores:

```yaml
packages:
  common_cells:
    revision: 290c010c26569ec18683510e1688536f98768000
    version: 1.21.0
    source:
      Git: "https://github.com/pulp-platform/common_cells.git"
    dependencies:
      - tech_cells_generic
```

- **revision:** A Git commit identifier for Git sources; `sha256-v1:<64 lowercase hex>` for content-locked Path sources; `null` for unlocked Path sources.
- **version:** The resolved SemVer version for a version-selected Git dependency; `null` for Path sources and Git dependencies without a selected version.
- **source:** The Git URL or local Path providing the package.
- **dependencies:** A list of other packages that this specific package depends on, ensuring the entire tree is captured.

## Best Practices

- **Commit it:** Always check `Bender.lock` into your version control (Git).
- **Update with intention:** Only run `bender update` when you actually want to pull in newer versions of your dependencies.
- **Review changes:** When `Bender.lock` changes, review the diff to see exactly which packages were upgraded.

## Frozen Manifests

If you want to prevent accidental updates to your project's dependency tree, you can set `frozen: true` in your [`Bender.yml`](./manifest.md). 

```yaml
package:
  name: my_chip

frozen: true # Prevents 'bender update' from running
```

`frozen` is a top-level manifest field, not a member of the `package` block.

When `frozen: true` is set, `bender update`, `clone`, and `snapshot` will fail until you explicitly unfreeze the manifest. This is mostly recommended for late-stage tape-outs.


## Path content locks and migration

```yaml
packages:
  router:
    revision: sha256-v1:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    version: null
    source:
      Path: ip/router
    dependencies: []
```

The digest above illustrates the format only. Bender calculates the actual value.
The Source type determines how to interpret Revision; a content digest is never a
Git checkout identifier. Unsupported `sha256:` drafts and malformed values are
rejected rather than silently replaced.

The root lockfile records the dependency revisions this root accepts. A child's
own lockfile participates as raw content in that child's identity, but its entries
do not override the root's graph. Update never rewrites child lockfiles.

Legacy and Clone `null` entries remain readable. Ordinary consumers warn, strict
verification rejects them, and an authorized Update calculates their revisions.
Reading a lockfile never implicitly migrates those entries. Calculation failures
never become `null`.

All version-selection commands share deterministic, atomic replacement. Identical
bytes are not rewritten. Preflight/replacement failure preserves the old lock;
failure in checkout after replacement retains the new lock. Root content identity
reflects its own lockfile bytes, even when later dependency verification fails.

Use a content-revision-capable Bender throughout the toolchain. Testing against
the immediately preceding repository version showed that it can read new locks
but does not verify Path content, and its Update resets Path revisions to `null`.
YAML compatibility therefore does not preserve integrity guarantees. CI should
use `bender revision --verify` with the new binary. No additional lockfile version
field or automatic old-tool gate is introduced by this feature. See
[Content Revision](./content_revision.md) for identity boundaries.
