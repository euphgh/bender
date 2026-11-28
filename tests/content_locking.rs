use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path, process::Output};
use tempfile::TempDir;

fn put(root: &Path, path: &str, data: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap();
}
fn fixture() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    put(
        root.path(),
        "Bender.yml",
        "package: { name: root }\ndependencies:\n  a: { path: a }\n  b: { path: b }\n",
    );
    for name in ["a", "b"] {
        put(
            root.path(),
            &format!("{name}/Bender.yml"),
            &format!("package: {{ name: {name} }}\nsources: [rtl.sv]\n"),
        );
        put(root.path(), &format!("{name}/rtl.sv"), "initial");
    }
    root
}
fn run(root: &Path, args: &[&str]) -> Output {
    cargo_bin_cmd!()
        .arg("-d")
        .arg(root)
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}
fn success(root: &Path, args: &[&str]) -> Output {
    let out = run(root, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
fn lock(root: &Path) -> bender::config::Locked {
    bender::lockfile::read_lockfile(&root.join("Bender.lock"), root).unwrap()
}
#[test]
fn update_locks_content_preserves_unchanged_bytes_and_accepts_explicit_changes() {
    let root = fixture();
    success(root.path(), &["update", "--no-checkout"]);
    let initial = lock(root.path());
    for name in ["a", "b"] {
        assert_eq!(
            initial.packages[name].revision.as_deref(),
            Some(
                bender::content_revision::calculate_content_revision(&root.path().join(name))
                    .unwrap()
                    .to_string()
                    .as_str()
            )
        );
    }
    let before = fs::metadata(root.path().join("Bender.lock"))
        .unwrap()
        .modified()
        .unwrap();
    success(root.path(), &["update"]);
    assert_eq!(
        before,
        fs::metadata(root.path().join("Bender.lock"))
            .unwrap()
            .modified()
            .unwrap()
    );
    put(root.path(), "a/rtl.sv", "modified");
    success(root.path(), &["update", "a"]);
    let after = lock(root.path());
    assert_ne!(initial.packages["a"].revision, after.packages["a"].revision);
    assert_eq!(initial.packages["b"].revision, after.packages["b"].revision);
}
#[test]
fn selective_update_cannot_accept_unrelated_changes_even_without_checkout() {
    for args in [
        vec!["update", "a", "--no-checkout"],
        vec!["update", "--new-only"],
    ] {
        let root = fixture();
        success(root.path(), &["update"]);
        let before = fs::read(root.path().join("Bender.lock")).unwrap();
        put(root.path(), "b/rtl.sv", "modified");
        let out = run(root.path(), &args);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("RevisionMismatch"));
        assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
    }
}
#[test]
fn calculation_errors_and_invalid_revisions_preserve_old_lock() {
    let root = fixture();
    success(root.path(), &["update"]);
    let before = fs::read(root.path().join("Bender.lock")).unwrap();
    fs::remove_file(root.path().join("a/rtl.sv")).unwrap();
    assert!(!run(root.path(), &["update"]).status.success());
    assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
}

#[test]
fn selective_legacy_locking_and_invalid_revision_rejection() {
    let root = fixture();
    success(root.path(), &["update"]);
    let mut old = lock(root.path());
    old.packages.get_mut("b").unwrap().revision = None;
    bender::lockfile::write_lockfile(&old, &root.path().join("Bender.lock"), root.path()).unwrap();
    let output = success(root.path(), &["update", "a"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("UNLOCKED_PATH"));
    assert!(lock(root.path()).packages["b"].revision.is_none());
    success(root.path(), &["update", "b"]);
    assert!(lock(root.path()).packages["b"].revision.is_some());
    let text = fs::read_to_string(root.path().join("Bender.lock"))
        .unwrap()
        .replace("sha256-v1:", "sha256:");
    fs::write(root.path().join("Bender.lock"), &text).unwrap();
    assert!(!run(root.path(), &["update"]).status.success());
    assert_eq!(
        fs::read_to_string(root.path().join("Bender.lock")).unwrap(),
        text
    );
}

#[test]
fn recursive_shared_dependency_and_new_only_scope() {
    let root = fixture();
    put(
        root.path(),
        "a/Bender.yml",
        "package: { name: a }\ndependencies: { c: { path: ../c } }\nsources: [rtl.sv]\n",
    );
    put(
        root.path(),
        "b/Bender.yml",
        "package: { name: b }\ndependencies: { c: { path: ../c } }\nsources: [rtl.sv]\n",
    );
    put(
        root.path(),
        "c/Bender.yml",
        "package: { name: c }\nsources: [rtl.sv]\n",
    );
    put(root.path(), "c/rtl.sv", "old");
    put(
        root.path(),
        "a/Bender.lock",
        "child lock stays raw and independent",
    );
    success(root.path(), &["update"]);
    let before = lock(root.path());
    let debug = success(root.path(), &["-vv", "script", "flist"]);
    assert_eq!(
        String::from_utf8_lossy(&debug.stderr)
            .matches("content revision hash:")
            .count(),
        3
    );
    put(root.path(), "c/rtl.sv", "new");
    assert!(!run(root.path(), &["update", "a"]).status.success());
    success(root.path(), &["update", "a", "--recursive"]);
    let after = lock(root.path());
    assert_ne!(before.packages["c"].revision, after.packages["c"].revision);
    assert_eq!(before.packages["b"].revision, after.packages["b"].revision);
    assert_eq!(
        fs::read_to_string(root.path().join("a/Bender.lock")).unwrap(),
        "child lock stays raw and independent"
    );
    put(
        root.path(),
        "Bender.yml",
        "package: { name: root }\ndependencies:\n  a: { path: a }\n  b: { path: b }\n  d: { path: d }\n",
    );
    put(root.path(), "d/Bender.yml", "package: { name: d }\n");
    success(root.path(), &["update", "--new-only"]);
    assert!(lock(root.path()).packages["d"].revision.is_some());
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn git_fixture() -> TempDir {
    let root = fixture();
    put(
        root.path(),
        "origin/Bender.yml",
        "package: { name: parent }\nsources: [rtl.sv]\ndependencies: { child: { path: child } }\n",
    );
    put(root.path(), "origin/rtl.sv", "parent");
    put(
        root.path(),
        "origin/child/Bender.yml",
        "package: { name: child }\nsources: [rtl.sv]\n",
    );
    put(root.path(), "origin/child/rtl.sv", "committed");
    git(&root.path().join("origin"), &["init", "-q"]);
    git(&root.path().join("origin"), &["add", "."]);
    git(
        &root.path().join("origin"),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "initial",
        ],
    );
    put(
        root.path(),
        "Bender.yml",
        &format!(
            "package: {{ name: root }}\ndependencies:\n  parent: {{ git: '{}', rev: HEAD }}\n  a: {{ path: a }}\n",
            root.path().join("origin").display()
        ),
    );
    root
}
#[test]
fn git_owned_path_is_materialized_before_locking_without_final_checkout() {
    let root = git_fixture();
    success(root.path(), &["update", "--no-checkout"]);
    let locked = lock(root.path());
    let bender::config::LockedSource::Path(path) = &locked.packages["child"].source else {
        panic!()
    };
    assert_eq!(
        locked.packages["child"].revision.as_deref(),
        Some(
            bender::content_revision::calculate_content_revision(path)
                .unwrap()
                .to_string()
                .as_str()
        )
    );
}

#[test]
fn clone_unlocks_only_its_scope_and_snapshot_hashes_committed_target_contents() {
    let root = git_fixture();
    success(root.path(), &["update"]);
    let initial = lock(root.path());
    success(root.path(), &["clone", "parent"]);
    let cloned = lock(root.path());
    assert!(cloned.packages["parent"].revision.is_none());
    assert!(cloned.packages["child"].revision.is_none());
    assert_eq!(
        initial.packages["a"].revision,
        cloned.packages["a"].revision
    );
    put(
        root.path(),
        "working_dir/parent/child/rtl.sv",
        "uncommitted different content",
    );
    let local = bender::content_revision::calculate_content_revision(
        &root.path().join("working_dir/parent/child"),
    )
    .unwrap()
    .to_string();
    success(root.path(), &["snapshot", "--no-skip"]);
    let after = lock(root.path());
    assert_eq!(
        initial.packages["parent"].revision,
        after.packages["parent"].revision
    );
    assert_eq!(
        initial.packages["child"].revision,
        after.packages["child"].revision
    );
    assert_ne!(
        after.packages["child"].revision.as_deref(),
        Some(local.as_str())
    );
    assert_eq!(initial.packages["a"].revision, after.packages["a"].revision);
}
#[test]
fn frozen_clone_and_snapshot_preserve_version_selection() {
    for command in ["clone", "snapshot"] {
        let root = git_fixture();
        success(root.path(), &["update"]);
        let manifest = fs::read_to_string(root.path().join("Bender.yml")).unwrap();
        put(
            root.path(),
            "Bender.yml",
            &format!("{manifest}frozen: true\n"),
        );
        let before = fs::read(root.path().join("Bender.lock")).unwrap();
        let args = if command == "clone" {
            vec!["clone", "parent"]
        } else {
            vec!["snapshot"]
        };
        assert!(!run(root.path(), &args).status.success());
        assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
        assert!(!root.path().join("Bender.local").exists());
    }
}

#[test]
fn snapshot_preflight_failure_preserves_lock_and_local_selection() {
    let root = git_fixture();
    success(root.path(), &["update"]);
    success(root.path(), &["clone", "parent"]);
    git(
        &root.path().join("working_dir/parent"),
        &[
            "remote",
            "set-url",
            "origin",
            "/nonexistent/bender-test-origin",
        ],
    );
    let before_lock = fs::read(root.path().join("Bender.lock")).unwrap();
    let before_local = fs::read(root.path().join("Bender.local")).unwrap();
    assert!(
        !run(root.path(), &["snapshot", "--no-skip"])
            .status
            .success()
    );
    assert_eq!(
        before_lock,
        fs::read(root.path().join("Bender.lock")).unwrap()
    );
    assert_eq!(
        before_local,
        fs::read(root.path().join("Bender.local")).unwrap()
    );
}
#[test]
fn audit_classifies_content_locked_paths_as_paths() {
    let root = fixture();
    success(root.path(), &["update"]);
    put(root.path(), "a/rtl.sv", "mismatch is not an audit failure");
    let output = success(root.path(), &["audit"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("content-locked"), "{text}");
    assert!(!text.contains("Hash"));
}

#[test]
fn explicit_verification_is_read_only_and_verified_identity_matches() {
    let root = fixture();
    let before = fs::read(root.path().join("Bender.yml")).unwrap();
    assert!(!run(root.path(), &["verify"]).status.success());
    assert!(!root.path().join("Bender.lock").exists());
    assert!(!root.path().join(".bender").exists());
    success(root.path(), &["update"]);
    let plain = success(root.path(), &["revision"]).stdout;
    success(root.path(), &["verify", "--strict"]);
    assert_eq!(
        plain,
        success(root.path(), &["revision", "--verify"]).stdout
    );
    let lock_before = fs::read(root.path().join("Bender.lock")).unwrap();
    put(root.path(), "a/rtl.sv", "mismatch");
    let output = run(root.path(), &["revision", "--verify"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        lock_before,
        fs::read(root.path().join("Bender.lock")).unwrap()
    );
    assert_eq!(before, fs::read(root.path().join("Bender.yml")).unwrap());
    assert_eq!(plain, success(root.path(), &["revision"]).stdout);
}
#[test]
fn strict_verification_rejects_unlocked_dependencies_and_missing_checkouts() {
    let root = fixture();
    success(root.path(), &["update"]);
    let mut locked = lock(root.path());
    locked.packages.get_mut("a").unwrap().revision = None;
    bender::lockfile::write_lockfile(&locked, &root.path().join("Bender.lock"), root.path())
        .unwrap();
    success(root.path(), &["verify"]);
    assert!(!run(root.path(), &["verify", "--strict"]).status.success());
    let root = git_fixture();
    success(root.path(), &["update"]);
    success(root.path(), &["verify", "--strict"]);
    let output = success(root.path(), &["path", "parent"]);
    let checkout = std::path::PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    fs::remove_dir_all(&checkout).unwrap();
    assert!(!run(root.path(), &["verify"]).status.success());
    assert!(!checkout.exists());
}

#[test]
fn verification_preserves_package_links_and_detects_source_overrides() {
    let root = fixture();
    success(root.path(), &["update"]);
    let manifest = fs::read_to_string(root.path().join("Bender.yml")).unwrap();
    put(
        root.path(),
        "Bender.yml",
        &format!("{manifest}workspace:\n  package_links: {{ links/a: a }}\n"),
    );
    success(root.path(), &["verify", "--strict"]);
    assert!(!root.path().join("links").exists());
    put(root.path(), "override/Bender.yml", "package: { name: a }\n");
    put(
        root.path(),
        "Bender.local",
        "overrides: { a: { path: override } }\n",
    );
    let before = fs::read(root.path().join("Bender.lock")).unwrap();
    let out = success(root.path(), &["verify"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("SOURCE_MISMATCH"));
    let out = run(root.path(), &["revision", "--verify"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
    assert!(!root.path().join("links").exists());
}

#[test]
fn strict_git_verification_checks_managed_dirt_but_not_unmanaged_notes() {
    let root = git_fixture();
    success(root.path(), &["update"]);
    let output = success(root.path(), &["path", "parent"]);
    let checkout = std::path::PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    put(&checkout, "NOTES.txt", "unmanaged");
    success(root.path(), &["verify", "--strict"]);
    put(&checkout, "rtl.sv", "dirty");
    success(root.path(), &["verify"]);
    assert!(!run(root.path(), &["verify", "--strict"]).status.success());
}

#[test]
fn consumers_reject_mismatch_before_output_and_path_checks_only_selected_packages() {
    let root = fixture();
    success(root.path(), &["update"]);
    put(root.path(), "b/rtl.sv", "modified");
    for args in [
        vec!["checkout"],
        vec!["sources"],
        vec!["script", "flist"],
        vec!["fusesoc"],
        vec!["path", "a", "b"],
    ] {
        let output = run(root.path(), &args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("RevisionMismatch"),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    success(root.path(), &["path", "a"]);
    success(root.path(), &["packages"]);
    success(root.path(), &["config"]);
    success(root.path(), &["audit"]);
}

#[test]
fn cloned_development_consumption_warns_until_explicit_relocking() {
    let root = git_fixture();
    success(root.path(), &["update"]);
    success(root.path(), &["clone", "parent"]);
    put(
        root.path(),
        "working_dir/parent/child/rtl.sv",
        "development",
    );
    let before = fs::read(root.path().join("Bender.lock")).unwrap();
    let output = success(root.path(), &["sources"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("UNLOCKED_PATH"));
    assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
    assert!(!run(root.path(), &["verify", "--strict"]).status.success());
    success(root.path(), &["update"]);
    put(root.path(), "working_dir/parent/child/rtl.sv", "next edit");
    assert!(!run(root.path(), &["sources"]).status.success());
}

#[test]
fn consumption_is_target_independent_and_does_not_create_links_or_core_files() {
    let root = fixture();
    put(
        root.path(),
        "Bender.yml",
        "package: { name: root }\ndependencies:\n  a: { path: a }\n  b: { path: b, target: simulation }\nworkspace:\n  package_links: { links/b: b }\n",
    );
    success(root.path(), &["update"]);
    let link = root.path().join("links/b");
    if link.is_symlink() {
        #[cfg(unix)]
        fs::remove_file(&link).unwrap();
        #[cfg(windows)]
        fs::remove_dir(&link).unwrap();
    }
    put(root.path(), "b/rtl.sv", "mismatch");
    put(root.path(), "root.core", "existing core");
    let output = run(root.path(), &["script", "flist", "-t", "synthesis"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!link.exists());
    assert!(!run(root.path(), &["fusesoc"]).status.success());
    assert_eq!(
        fs::read(root.path().join("root.core")).unwrap(),
        b"existing core"
    );
    assert!(!root.path().join("a/a.core").exists());
    success(root.path(), &["path", "a"]);
    assert!(!link.exists());
}
#[cfg(feature = "slang")]
#[test]
fn pickle_preserves_existing_output_on_mismatch() {
    let root = fixture();
    success(root.path(), &["update"]);
    put(root.path(), "a/rtl.sv", "mismatch");
    let output_path = root.path().join("existing.sv");
    fs::write(&output_path, "preserve").unwrap();
    let output = run(
        root.path(),
        &["pickle", "-o", output_path.to_str().unwrap()],
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("RevisionMismatch"));
    assert_eq!(fs::read(output_path).unwrap(), b"preserve");
}
#[test]
fn root_only_fusesoc_does_not_require_a_dependency_lock() {
    let root = fixture();
    put(
        root.path(),
        "Bender.yml",
        "package: { name: root }\nsources: [rtl.sv]\ndependencies: { missing: { path: unavailable } }\n",
    );
    put(root.path(), "rtl.sv", "module top; endmodule");
    success(root.path(), &["fusesoc", "--single"]);
    assert!(!root.path().join("Bender.lock").exists());
    assert!(!root.path().join(".bender").exists());
}
#[test]
fn local_override_consumption_uses_effective_path_without_rewriting_lock() {
    let root = fixture();
    success(root.path(), &["update"]);
    put(
        root.path(),
        "override/Bender.yml",
        "package: { name: a }\nsources: [override.sv]\n",
    );
    put(
        root.path(),
        "override/override.sv",
        "module override_a; endmodule",
    );
    put(
        root.path(),
        "Bender.local",
        "overrides: { a: { path: override } }\n",
    );
    let before = fs::read(root.path().join("Bender.lock")).unwrap();
    let output = success(root.path(), &["path", "a"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("override"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("SOURCE_MISMATCH"));
    assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
}

#[test]
fn lock_commit_survives_later_checkout_failure_and_changes_root_identity() {
    let root = fixture();
    success(root.path(), &["update"]);
    let before_lock = fs::read(root.path().join("Bender.lock")).unwrap();
    let before_revision = success(root.path(), &["revision"]).stdout;
    put(
        root.path(),
        "origin/Bender.yml",
        "package: { name: broken }\nsources: { files: [], external_flists: [not-generated.f] }\n",
    );
    git(&root.path().join("origin"), &["init", "-q"]);
    git(&root.path().join("origin"), &["add", "."]);
    git(
        &root.path().join("origin"),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "unbuilt",
        ],
    );
    put(
        root.path(),
        "Bender.yml",
        &format!(
            "package: {{ name: root }}\ndependencies: {{ broken: {{ git: '{}', rev: HEAD }} }}\n",
            root.path().join("origin").display()
        ),
    );
    let output = run(root.path(), &["update"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("external flist"));
    let after = lock(root.path());
    assert!(after.packages.contains_key("broken"));
    assert_ne!(
        before_lock,
        fs::read(root.path().join("Bender.lock")).unwrap()
    );
    assert_ne!(before_revision, success(root.path(), &["revision"]).stdout);
    assert!(!run(root.path(), &["revision", "--verify"]).status.success());
}
#[test]
fn verification_rejects_cycles_and_invalid_formats_without_mutation() {
    let root = fixture();
    success(root.path(), &["update"]);
    let mut locked = lock(root.path());
    locked
        .packages
        .get_mut("a")
        .unwrap()
        .dependencies
        .insert("b".into());
    locked
        .packages
        .get_mut("b")
        .unwrap()
        .dependencies
        .insert("a".into());
    let cycle = serde_yaml_ng::to_string(&locked).unwrap();
    fs::write(root.path().join("Bender.lock"), &cycle).unwrap();
    let output = run(root.path(), &["verify"]);
    assert!(!output.status.success());
    // A cycle must be rejected without invoking dependency preparation.
    assert_eq!(
        cycle,
        fs::read_to_string(root.path().join("Bender.lock")).unwrap()
    );
}
#[test]
fn full_graph_consumption_hashes_each_path_package_once() {
    let root = fixture();
    success(root.path(), &["update"]);
    let output = success(root.path(), &["-vv", "script", "flist"]);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        diagnostic.matches("content revision hash:").count(),
        2,
        "{diagnostic}"
    );
}
#[cfg(unix)]
#[test]
fn builtins_win_over_plugins_and_unknown_commands_keep_plugin_dispatch() {
    use std::os::unix::fs::PermissionsExt;
    let root = fixture();
    put(
        root.path(),
        "Bender.yml",
        "package: { name: root }\nplugins: { revision: plugin.sh, verify: plugin.sh, hello: plugin.sh }\n",
    );
    put(
        root.path(),
        "plugin.sh",
        "#!/bin/sh\nprintf plugin-result\\n\n",
    );
    fs::set_permissions(
        root.path().join("plugin.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let revision = success(root.path(), &["revision"]);
    assert!(revision.stdout.starts_with(b"sha256-v1:"));
    success(root.path(), &["update"]);
    assert!(success(root.path(), &["verify"]).stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&success(root.path(), &["hello"]).stdout).contains("plugin-result")
    );
}

#[test]
fn snapshot_does_not_lock_dirty_target_checkout_as_committed_content() {
    let root = git_fixture();
    success(root.path(), &["update"]);
    let initial = lock(root.path());
    let bender::config::LockedSource::Path(target_child) = &initial.packages["child"].source else {
        panic!()
    };
    success(root.path(), &["clone", "parent"]);
    put(target_child, "rtl.sv", "dirty cached target");
    let before = fs::read(root.path().join("Bender.lock")).unwrap();
    let before_local = fs::read(root.path().join("Bender.local")).unwrap();
    let out = run(root.path(), &["snapshot"]);
    // Either prepare clean target content, or reject before persisting selection.
    if out.status.success() {
        assert_eq!(
            lock(root.path()).packages["child"].revision,
            initial.packages["child"].revision
        );
    } else {
        assert_eq!(before, fs::read(root.path().join("Bender.lock")).unwrap());
        assert_eq!(
            before_local,
            fs::read(root.path().join("Bender.local")).unwrap()
        );
    }
}

#[test]
fn strict_verify_rejects_ignored_but_explicitly_managed_generated_content() {
    let root = git_fixture();
    put(root.path(), "origin/.gitignore", "generated.sv\n");
    put(
        root.path(),
        "origin/Bender.yml",
        "package: { name: parent }\nsources: [rtl.sv, generated.sv]\ndependencies: { child: { path: child } }\n",
    );
    git(&root.path().join("origin"), &["add", "."]);
    git(
        &root.path().join("origin"),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "generated input",
        ],
    );
    success(root.path(), &["update"]);
    let path = success(root.path(), &["path", "parent"]);
    let path = std::path::PathBuf::from(String::from_utf8(path.stdout).unwrap().trim());
    put(&path, "generated.sv", "uncommitted generated RTL");
    assert!(!run(root.path(), &["verify", "--strict"]).status.success());
}

#[test]
fn nested_clone_and_new_commit_snapshot_restore_all_path_revisions() {
    let root = git_fixture();
    put(
        root.path(),
        "origin/child/Bender.yml",
        "package: { name: child }\nsources: [rtl.sv]\ndependencies: { leaf: { path: leaf } }\n",
    );
    put(
        root.path(),
        "origin/child/leaf/Bender.yml",
        "package: { name: leaf }\nsources: [leaf.sv]\n",
    );
    put(root.path(), "origin/child/leaf/leaf.sv", "leaf");
    git(&root.path().join("origin"), &["add", "."]);
    git(
        &root.path().join("origin"),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "nested leaf",
        ],
    );
    success(root.path(), &["update"]);
    success(root.path(), &["clone", "parent"]);
    let cloned = lock(root.path());
    for name in ["parent", "child", "leaf"] {
        assert!(cloned.packages[name].revision.is_none());
    }
    let bender::config::LockedSource::Path(leaf) = &cloned.packages["leaf"].source else {
        panic!()
    };
    assert_eq!(fs::read(leaf.join("leaf.sv")).unwrap(), b"leaf");
    put(
        root.path(),
        "working_dir/parent/child/leaf/leaf.sv",
        "committed new leaf",
    );
    let working = root.path().join("working_dir/parent");
    git(&working, &["add", "."]);
    git(
        &working,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "new leaf",
        ],
    );
    git(
        &working,
        &["push", "origin", "HEAD:refs/heads/snapshot-test"],
    );
    let revision =
        bender::content_revision::calculate_content_revision(&working.join("child/leaf"))
            .unwrap()
            .to_string();
    success(root.path(), &["snapshot"]);
    assert_eq!(
        lock(root.path()).packages["leaf"].revision.as_deref(),
        Some(revision.as_str())
    );
    success(root.path(), &["verify", "--strict"]);
}
