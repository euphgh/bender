# Continuous Integration

CI should consume reviewed dependency selections and verify available contents before generating build artifacts. Use a pinned binary built from this fork with Content Revision support. An upstream binary with the same version number is not a substitute, and the older `0.31.0` installer examples do not provide this gate.

## Reproducibility

Commit `Bender.lock` and **test that it exists before checkout**. Otherwise checkout can implicitly create a lock by updating. Normal CI should never run `bender update`. Supply Path dependencies through your project checkout or a separate controlled provisioning step; their hashes cannot fetch historical files.

Use this sequence after installing the correct binary and providing Path contents:

```sh
test -f Bender.lock || exit 1
bender checkout || exit 1
bender verify --strict || exit 1
RTL_REVISION=$(bender revision --verify) || exit 1
printf '%s\n' "$RTL_REVISION" > rtl-revision.txt
```

Explicit verification never downloads or repairs missing checkouts. Checkout prepares Git contents, then strict verification rejects unlocked Path entries, temporary source mismatches, and uncommitted managed Git changes. The recorded identity is not a complete build hash; also record targets, defines, parameters, tool versions, and external inputs. Keep inputs stable until compilation. See [Content Locking](./content_locking.md#recording-build-provenance) for safe artifact replacement.

## Building the Pinned Tool

For either CI provider, prepare an immutable checkout of this fork in a separate tools directory and build it before running the project job. The supplied command needs Rust 1.89.0 or newer, CMake 3.24 or newer, and installed `clang`/`clang++` with C++20 support for the default Slang feature. It also needs Git and access to the fork and Cargo dependencies.

```sh
# Set these in CI configuration: this fork's URL and a reviewed full commit SHA.
: "${BENDER_FORK_URL:?set the fork URL}"
: "${BENDER_FORK_COMMIT:?set a full commit SHA}"
: "${BENDER_TOOLS_DIR:?set an absolute, separate tools directory}"
git clone "$BENDER_FORK_URL" "$BENDER_TOOLS_DIR/bender" || exit 1
git -C "$BENDER_TOOLS_DIR/bender" checkout --detach "$BENDER_FORK_COMMIT" || exit 1
test "$(git -C "$BENDER_TOOLS_DIR/bender" rev-parse HEAD)" = "$BENDER_FORK_COMMIT" || exit 1
CC=clang CXX=clang++ cargo build --locked --release \
    --manifest-path "$BENDER_TOOLS_DIR/bender/Cargo.toml" || exit 1
export PATH="$BENDER_TOOLS_DIR/bender/target/release:$PATH"
bender revision --help
bender verify --help
```

<a id="bender-install"></a>

Alternatively distribute that pinned build as an internal CI artifact and record its commit and checksum. The upstream installation script and `pulp-platform/pulp-actions/bender-install` remain useful for upstream Git-only workflows, but must not be assumed to install this fork's verification feature.

## GitHub Actions

This example assumes the runner has the pinned fork binary on `PATH`, installed as above, and that Path packages are present in the checkout or provisioned before the verification step:

```yaml
steps:
  - uses: actions/checkout@v4
  - name: Verify dependencies and record package identity
    shell: bash
    run: |
      test -f Bender.lock
      bender checkout
      bender verify --strict
      RTL_REVISION=$(bender revision --verify)
      printf '%s\n' "$RTL_REVISION" > rtl-revision.txt
  - name: Generate simulation script
    shell: bash
    run: bender script vsim > compile.tcl
```

GitHub's Bash step exits on failure. For persistent artifact destinations use the [temporary-file pattern](./scripts.md#verification-and-output-files).

## GitLab CI

### Example Workflow

Use a runner or pinned internal image with the same fork binary and all required Path contents. The following job uses explicit failure checks:

```yaml
sim_job:
  stage: test
  script:
    - |
      test -f Bender.lock || exit 1
      bender checkout || exit 1
      bender verify --strict || exit 1
      RTL_REVISION=$(bender revision --verify) || exit 1
      printf '%s\n' "$RTL_REVISION" > rtl-revision.txt
      bender script vsim > compile.tcl || exit 1
      # Run your simulation tool here.
```

## Caching

You can cache the `.bender` directory to speed up pipelines. However, for most projects, the overhead of managing the cache (uploading/downloading) might outweigh the time saved by `bender checkout`, especially with fast network connections to Git remotes.

Caching is only recommended for projects with exceptionally large dependency trees or slow network access.

### Caching Examples

#### GitHub Actions
```yaml
  - name: Cache Bender dependencies
    uses: actions/cache@v4
    with:
      path: .bender
      key: bender-${{ hashFiles('**/Bender.lock') }}
```

#### GitLab CI
```yaml
cache:
  key:
    files:
      - Bender.lock
  paths:
    - .bender/
```

> **Note on Cache Keys:** We use the hash of [`Bender.lock`](../lockfile.md) as the cache key. This keys reuse to accepted selections, not proof of actual cached or Path contents. Run checkout and strict verification after restoring a cache; caches never replace validation.

## Sharing the Database Across Runs and Projects

When jobs run on a persistent runner, the bare git repositories Bender clones can be shared across CI runs and even across projects to drastically reduce fetch times and disk usage. The recommended way is the [`db_dir`](../configuration.md#db_dir) setting, which relocates *only* the bare repos and lock files; per-project working-tree checkouts stay under each project's own `.bender/` directory and cannot collide.

Place a [`Bender.local`](../local.md) in a parent directory of your projects so it is picked up automatically:

```yaml
db_dir: /var/cache/bender_shared
```

Every job on the runner now reuses the already-fetched Git data and serializes safely against concurrent jobs via per-dependency filesystem locks living next to the bare repos (`<db_dir>/git/db/`).

If you'd rather not place a `Bender.local` on the runner at all, exporting `BENDER_DB_DIR=/var/cache/bender_shared` in the job environment has the same effect — any project that explicitly sets `db_dir` in its own configuration overrides the env var.

> **Bender versions before 0.32** silently ignore both `db_dir` and `BENDER_DB_DIR` and fall back to their normal per-project `.bender/` cache, so the shared config above is safe to deploy on a runner that still hosts pinned-to-old-bender projects — those projects simply won't benefit from the shared cache, but they won't misbehave either.

### Sharing working-tree checkouts too

If you want to share the bare repos *and* the per-dependency working-tree checkouts (uncommon), use [`database`](../configuration.md#database) instead of `db_dir`:

```yaml
database: /var/cache/bender_shared
```

Caveat: two top-level projects with the same name will collide on the same `<database>/git/checkouts/<name>-<hash>/` directory. Give each top-level project its own `workspace.checkout_dir` in [`Bender.yml`](../manifest.md) so the checkouts remain isolated.
