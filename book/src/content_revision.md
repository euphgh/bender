# Content Revision

## What is a Content Revision?

A Content Revision identifies a package's own Bender-managed content, independently of Git. Run `bender revision` in a package to print its identity as `sha256-v1:<64 lowercase hex>`. Run `bender revision --files` to inspect the inputs. Neither command resolves, downloads, or verifies dependencies, and neither modifies files.

This feature is available in this fork. Use a binary built from a pinned content-revision-capable commit; the version number alone does not establish support. See [dependency management](./workflow/dependencies.md) for update and checkout workflows.

## Git Revisions and Content Revisions

Git dependencies remain locked to Git revisions. Path dependencies use Content Revisions, even when their directories are inside a Git working tree. Git can retrieve a recorded commit if it remains available from the remote. A content digest can detect changed Path files, but cannot download or restore their historical contents. You must provide those files yourself.

## What Content is Included?

A package's identity includes:

- The raw bytes of its `Bender.yml`, including formatting and comments.
- Its declared sources from **all targets**, including nested source groups and glob matches. Target selection and source-output filtering do not narrow the identity.
- All regular files recursively collected from its include directories, including exported and target-conditional directories. Collection is conservative; a header need not be used by a particular compilation.
- The raw bytes of each external filelist and the package-owned sources and include-directory contents recognized by Bender's existing filelist parser.
- Its own `Bender.lock`, when present, as raw bytes. Missing and empty lockfiles are different. Standalone calculation does not parse the lockfile or validate its entries.

Filelist paths are resolved relative to the filelist's directory. The parser splits whitespace, recognizes `+incdir+` and `+define+`, and ignores other `+...` options. Recursive `-f` directives are treated as source filenames, not expanded; quoted paths containing whitespace and arbitrary EDA dialects are unsupported. Hashing the filelist bytes does not prove coverage of inputs behind unknown options.

### Package boundaries

Each nested directory containing a `Bender.yml` belongs to a separate package. Implicit include-directory scans stop there; explicit source or include references into another package fail. Child packages are verified separately through the root dependency graph.

Managed source, include, and filelist declarations must be relative and remain within their owning package. Absolute managed declarations, escaping paths, internal symlinks, special files, unreadable files, and non-UTF-8 paths are rejected. This restriction does not prohibit a Path dependency from pointing to a separate package outside the root directory.

Implicit scans exclude internal state such as `.git`, `.bender`, `Bender.local`, and configured workspace checkout/link paths. Explicit declarations of excluded internal paths fail. Generated RTL that is declared as managed content must exist **before** locking or verification, even for an inactive target. Generate it first; calculation failures do not create unlocked entries.

## Package Identity and Dependency Locking

These are three separate operations:

| Operation | Purpose |
| :--- | :--- |
| `revision` | Calculate the current package's identity. |
| `update` | Accept dependency revisions within the authorized update scope and record them in the root lockfile. |
| `verify` | Check available dependencies against that existing lockfile. |

The root's identity does not recursively hash its dependencies. Changing a dependency's actual files without changing the root's own managed files or lockfile can leave the root revision unchanged while dependency verification fails. A child's own lockfile contributes to that child's identity, but does not override the root's selected dependency graph.

## Unlocked Dependencies

Legacy Path entries and dependencies put into development mode by `clone` can have `revision: null`. Ordinary consumers warn and permit their use; strict verification rejects them. An explicit, authorized `update` locks their current content. Reading an existing lockfile does not migrate null entries automatically. Newly resolved Path dependencies are locked by default; no opt-in field is needed.

A temporary local override whose effective source differs from the locked source is a **SourceMismatch**. Ordinary verification warns; strict verification rejects it. This is distinct from a content mismatch for an already locked Path dependency, which ordinary consumers also reject. See [Local Configuration](./local.md).

## Verification

`bender verify` checks the entire dependency graph using the existing root lockfile and locally available packages. `bender verify --strict` additionally rejects unlocked entries, source mismatches, and uncommitted changes to Git-managed content, including explicitly managed ignored/generated files.

`bender revision --verify` applies strict dependency verification before printing the root identity. On success the digest equals ordinary `revision` for the same root contents. On failure it emits no normal digest. All three commands are read-only: they do not update, download, check out dependencies, or maintain package links. Prepare missing checkouts separately.

Ordinary consumers also validate dependencies before emitting results. See the [command policy](./commands.md#verify----check-existing-dependency-locks-without-changing-files) for scope and the [dependency workflow](./workflow/dependencies.md) for recovery.

## Portability and Limitations

Identical package-relative inputs and bytes produce the same identity; ordinary timestamps and permissions are not hashed. Preserve generated files, environment-dependent path expansions, and file bytes across workspaces. On Windows, conflicting case variants are rejected instead of choosing a spelling. Windows/macOS validation and formal protocol freezing remain release gates for this fork; these instructions do not announce an upstream release.

A Content Revision is not a complete build hash. Record tool versions, targets, defines, parameters, and other external inputs separately. Collection is not full HDL preprocessing or complete EDA input analysis. Keep files stable during calculation and the subsequent build: Bender detects common concurrent changes but does not take an atomic filesystem snapshot.
