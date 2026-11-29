# Content Locking

Use this workflow to record and verify local Path dependencies. It requires this fork's content-revision-capable binary; see [Continuous Integration](./ci.md) for pinning the tool. For input coverage and identity boundaries, see [Content Revision](../content_revision.md).

## Declaring a Path Dependency

Start in an empty directory with `bender` on your `PATH`. Create a root package and a local `router` package, including their actual HDL files:

```sh
mkdir -p ip/router
cat > Bender.yml <<'EOF'
package:
  name: chip
dependencies:
  router: { path: ip/router }
sources:
  - chip.sv
EOF
cat > ip/router/Bender.yml <<'EOF'
package:
  name: router
sources:
  - router.sv
EOF
printf 'module chip; endmodule\n' > chip.sv
printf 'module router; endmodule\n' > ip/router/router.sv
```

The layout is:

```text
Bender.yml
chip.sv
ip/router/Bender.yml
ip/router/router.sv
```

Generate any declared RTL before locking. No Git repository is needed for this example.

## Locking Local Contents

```sh
bender update
bender revision
bender -d ip/router revision --files
```

Update writes the accepted router content revision to the root `Bender.lock`. Revision prints the root identity. The file listing shows the router manifest and source; it does not resolve dependencies. The actual digest depends on your file bytes, including comments and line endings.

## Detecting Content Changes

Edit the router source:

```sh
printf '// intended change\n' >> ip/router/router.sv
```

The following command is **expected to fail** with a content mismatch and a nonzero exit status, before producing normal script output:

```sh
bender script verilator
```

The root's ordinary `bender revision` can still be unchanged because the root lockfile and its own files have not changed. It does not validate dependencies. To investigate the affected package's inputs, use `bender -d ip/router revision --files`.

## Accepting Changes

After reviewing the edit, explicitly accept it:

```sh
bender update router
bender checkout
```

Checkout validates the supplied Path files; it cannot recover historical Path contents. If the edit was unintended, restore the files from your own version control or backup instead of accepting them.

Update scope matters:

| Invocation | Accepted changes |
| :--- | :--- |
| `bender update` | All resolved dependencies, including current Path contents. |
| `bender update router` | Selected package; existing child dependencies remain outside the scope. |
| `bender update router --recursive` | Selected package and its recursive dependency scope. |
| `bender update --new-only` | Newly resolved dependencies; existing revisions remain selected and are checked. |

New Path dependencies are locked. An already locked dependency that changed **outside** the update scope blocks the operation before lockfile replacement. Existing unlocked entries outside the scope remain null with a warning. Do not use a broader update merely to silence a mismatch; review the changes you intend to accept.

`--no-checkout` skips the final checkout, not preparation needed to compute and validate contents. It is not a no-download or no-filesystem-write guarantee. Required preflight failures preserve the old lock. If checkout fails after a successful lockfile replacement, the new lock remains and the command returns nonzero. There is no transaction rolling back every checkout, local configuration file, and lockfile together.

## Verifying Dependencies

```sh
bender verify --strict
bender revision --verify
```

These now succeed. Verified revision prints the same root identity as ordinary revision for the same root bytes, after strict full-graph dependency checks. Explicit verification is read-only: missing checkouts must be prepared separately with `bender checkout`. It never creates a missing lockfile or silently accepts changed files.

Normal `bender verify` permits unlocked Path dependencies and temporary source mismatches with warnings. Strict verification rejects them and uncommitted changes to managed Git files. Ordinary consumers reject locked Path mismatches even when target or package output filters would omit the affected files. See the [command policy](../commands.md#verify-----check-existing-dependency-locks-without-changing-files).

## Recording Build Provenance

Capture the verified identity before writing the record:

```sh
RTL_REVISION=$(bender revision --verify) || exit 1
printf '%s\n' "$RTL_REVISION" > rtl-revision.txt
```

This records a verified **package identity**, not a complete build hash. Also record targets, defines, parameters, tool versions, and external build inputs. Keep inputs stable between verification and compilation.

Bender emits no normal digest on verification failure, but `bender revision --verify > rtl-revision.txt` lets the shell truncate an existing file before Bender starts. To preserve an old artifact until a new command succeeds, use a temporary file in the same directory and then replace it:

```sh
tmp=$(mktemp ./rtl-revision.txt.XXXXXX) || exit 1
if bender revision --verify > "$tmp"; then
    mv -- "$tmp" rtl-revision.txt
else
    rm -f -- "$tmp"
    exit 1
fi
```

## Migrating Existing Projects

Use the content-revision-capable binary consistently for update and consumption. An older tool may read the YAML but skip content verification or reset Path revisions to null during update. A shared version number is not proof of support.

For existing `revision: null` Path entries, run an explicit `bender update <PKG>` (or a deliberately broader update), review and commit the lockfile diff, then run strict verification. Reading the lockfile does not migrate entries. Unsupported `sha256:` drafts and malformed revisions are rejected; no such draft format is supported as a migration input. Recalculate identities from the earlier internal raw-filelist-only draft with the current rules.

For iterative development, [Clone and Snapshot](./package_dev.md) provide a scoped transition between unlocked Path workspaces and Git revisions. Normal CI should consume a committed lockfile and never update it.
