# Bender Files

Bender relies on three core files to manage your hardware project. While they all use the YAML format, they serve very different roles in the development lifecycle.

## Comparison Overview

| Feature | [`Bender.yml`](./manifest.md) | [`Bender.lock`](./lockfile.md) | [`Bender.local`](./local.md) |
| :--- | :--- | :--- | :--- |
| **Role** | Manifest (Intent) | Accepted Revisions | Local Overrides |
| **Main Content** | Dependencies & Version Ranges | Git & Path Content Revisions | Local Paths & Tool Config |
| **Managed By** | User (Manual) | `update`, `snapshot`, `clone` | User, `clone`, or `snapshot` |
| **Version Control** | **Commit** | **Commit** | **Ignore** (`.gitignore`) |
| **Shared?** | Yes, with everyone | Yes, for reproducibility | No, unique to your machine |

## Summary of Roles

### [`Bender.yml`](./manifest.md) (The Manifest)
This is your **Intent**. It defines the requirements of your package. You use it to specify which other packages you need (e.g., "I need `axi` version `0.21.x`"). It is the only file required to define a Bender package.

### [`Bender.lock`](./lockfile.md) (The Lockfile)
This records the dependency graph and its **accepted revisions**: Git commits or Path content identities. Path entries can also be explicitly unlocked (`null`). Commit this file, supply local Path contents, and verify them before use. See [Content Revision](./content_revision.md) for the guarantees and limits.

### [`Bender.local`](./local.md) (Local Overrides)
This is your **Workspace**. It allows you to override the shared configuration for your local environment. Its most common use is to point a dependency to a local directory (via `bender clone`) so you can modify its code and see the effects immediately in your top-level project.

## Interaction Flow

1.  **Define** your requirements in [`Bender.yml`](./manifest.md).
2.  Run `bender update` to resolve those requirements into a fixed [`Bender.lock`](./lockfile.md).
3.  Run `bender checkout` to prepare Git dependencies and validate locally supplied Path contents against the lockfile.
4.  (Optional) Use [`Bender.local`](./local.md) to temporarily swap a dependency for a local version during development.
