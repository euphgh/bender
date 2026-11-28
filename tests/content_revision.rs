//! Standalone protocol and CLI acceptance tests. No network or dependency checkout.
use std::fs;
use std::path::Path;
use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;
use tempfile::TempDir;

fn put(root: &Path, path: &str, bytes: impl AsRef<[u8]>) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn package(sources: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "Bender.yml",
        format!("package:\n  name: example\n{sources}"),
    );
    dir
}

fn run(root: &Path, args: &[&str]) -> Output {
    cargo_bin_cmd!()
        .arg("-d")
        .arg(root)
        .arg("revision")
        .args(args)
        .env("PATH", "")
        .env_remove("BENDER_DIR")
        .env_remove("BENDER_SUPPRESS_WARNINGS")
        .output()
        .unwrap()
}

fn revision(root: &Path) -> String {
    let out = run(root, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let value = String::from_utf8(out.stdout).unwrap();
    assert!(value.starts_with("sha256-v1:"));
    assert_eq!(value.len(), 75);
    assert!(
        value[10..74]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert!(value.ends_with('\n'));
    value
}

fn fails(root: &Path, code: &str) {
    let out = run(root, &[]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn standalone_ignores_missing_dependencies_and_invalid_local_config() {
    let dir = package(
        "dependencies:\n  missing: { path: absent }\n  remote: { git: 'https://invalid.invalid/ip', rev: main }\nworkspace:\n  package_links:\n    linked: missing\n",
    );
    put(dir.path(), "Bender.local", "this is not valid YAML: [");
    let before = fs::read(dir.path().join("Bender.yml")).unwrap();
    assert_eq!(revision(dir.path()), revision(dir.path()));
    assert_eq!(before, fs::read(dir.path().join("Bender.yml")).unwrap());
    assert!(!dir.path().join("Bender.lock").exists());
    assert!(!dir.path().join(".bender").exists());
    assert!(!dir.path().join("linked").exists());
}

#[test]
fn lockfile_is_optional_raw_content_not_parsed() {
    let dir = package("");
    let missing = revision(dir.path());
    put(dir.path(), "Bender.lock", "");
    let empty = revision(dir.path());
    assert_ne!(missing, empty);
    put(dir.path(), "Bender.lock", [0xff, 0, 1]);
    assert_ne!(empty, revision(dir.path()));
    fs::remove_file(dir.path().join("Bender.lock")).unwrap();
    assert_eq!(missing, revision(dir.path()));
}

#[test]
fn all_targets_typed_sources_globs_and_headers_are_managed() {
    let dir = package(
        "export_include_dirs: [export]\nsources:\n  - rtl/*.sv\n  - target: simulation\n    include_dirs: [include]\n    files:\n      - { sv: tb/top.sv }\n      - { v: tb/old.v }\n      - { vhd: tb/other.vhd }\n",
    );
    let paths = [
        "rtl/a.sv",
        "tb/top.sv",
        "tb/old.v",
        "tb/other.vhd",
        "include/sub/data.bin",
        "export/header.svh",
    ];
    for path in paths {
        put(dir.path(), path, "original");
    }
    let initial = revision(dir.path());
    for target in ["synthesis", "simulation", "not_declared"] {
        let out = run(dir.path(), &["-t", target]);
        assert!(out.status.success());
        assert_eq!(out.stdout, initial.as_bytes());
    }
    for path in paths {
        put(dir.path(), path, "changed");
        assert_ne!(initial, revision(dir.path()), "{path}");
        put(dir.path(), path, "original");
        assert_eq!(initial, revision(dir.path()));
    }
    put(dir.path(), "rtl/new.sv", "new glob match");
    assert_ne!(initial, revision(dir.path()));
}

#[test]
fn files_are_sorted_normalized_and_deduplicated() {
    let dir = package(
        "sources:\n  - rtl/./a.sv\n  - rtl/sub/../a.sv\n  - include_dirs: [rtl]\n    files: [rtl/a.sv]\n",
    );
    put(dir.path(), "rtl/a.sv", "a");
    fs::create_dir(dir.path().join("rtl/sub")).unwrap();
    let out = run(dir.path(), &["--files"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"Bender.yml\nrtl/a.sv\n");
}

#[test]
fn flists_cover_raw_bytes_sources_and_headers() {
    let dir = package("sources:\n  external_flists: [lists/files.f]\n");
    put(
        dir.path(),
        "lists/files.f",
        "../rtl.sv\n+incdir+../include\n",
    );
    fails(dir.path(), "SourceFileNotFound");
    put(dir.path(), "rtl.sv", "original");
    fails(dir.path(), "IncludeDirNotFound");
    put(dir.path(), "include/header.svh", "original");
    let initial = revision(dir.path());
    for file in ["rtl.sv", "include/header.svh"] {
        put(dir.path(), file, "changed");
        assert_ne!(initial, revision(dir.path()));
        put(dir.path(), file, "original");
    }
    put(
        dir.path(),
        "lists/files.f",
        "# comment\n../rtl.sv\n+incdir+../include\n+define+TEST\n",
    );
    assert_ne!(initial, revision(dir.path()));
    assert_eq!(
        run(dir.path(), &["--files"]).stdout,
        b"Bender.yml\ninclude/header.svh\nlists/files.f\nrtl.sv\n"
    );
    put(dir.path(), "lists/files.f", [0xff, 0, 0xfe]);
    fails(dir.path(), "external flist");
}

#[cfg(unix)]
#[test]
fn flist_names_are_literal_even_when_they_contain_glob_characters() {
    let dir = package("sources: { external_flists: ['files?.f'] }\n");
    put(dir.path(), "files?.f", "# empty filelist");
    let before = revision(dir.path());
    put(dir.path(), "files1.f", "unrelated");
    assert_eq!(before, revision(dir.path()));
    let out = run(dir.path(), &["--files"]);
    assert_eq!(out.stdout, b"Bender.yml\nfiles?.f\n");
}

#[test]
fn flist_inputs_still_count_when_independently_declared() {
    let dir = package("sources:\n  external_flists: [files.f]\n  files: [rtl.sv]\n");
    put(dir.path(), "files.f", "rtl.sv\n");
    put(dir.path(), "rtl.sv", "old");
    let before = revision(dir.path());
    put(dir.path(), "rtl.sv", "new");
    assert_ne!(before, revision(dir.path()));
}

#[test]
fn nested_packages_are_pruned_from_include_scan() {
    let dir = package("sources:\n  include_dirs: [include]\n  files: []\n");
    put(dir.path(), "include/ours.svh", "ours");
    put(
        dir.path(),
        "include/child/Bender.yml",
        "even an invalid manifest is a boundary",
    );
    put(dir.path(), "include/child/rtl.sv", "child");
    let before = revision(dir.path());
    put(dir.path(), "include/child/rtl.sv", "changed");
    put(dir.path(), "include/child/Bender.lock", "changed");
    assert_eq!(before, revision(dir.path()));
}

#[test]
fn explicit_nested_sources_and_include_directories_are_rejected() {
    for sources in [
        "sources: [child/rtl.sv]\n",
        "export_include_dirs: [child]\n",
        "export_include_dirs: [child/include]\n",
    ] {
        let dir = package(sources);
        put(dir.path(), "child/Bender.yml", "package: { name: child }\n");
        put(dir.path(), "child/rtl.sv", "child");
        fs::create_dir(dir.path().join("child/include")).unwrap();
        fails(dir.path(), "OverlappingPackageContent");
    }
}

#[test]
fn package_root_include_excludes_internal_state() {
    let dir = package(
        "export_include_dirs: ['.']\nworkspace:\n  checkout_dir: checkout\n  package_links:\n    links/child: child\n",
    );
    let before = revision(dir.path());
    for path in [
        ".git/config",
        ".bender/cache",
        "Bender.local",
        "checkout/file",
        "links/child/file",
    ] {
        put(dir.path(), path, "internal");
    }
    assert_eq!(before, revision(dir.path()));
    put(dir.path(), "README", "included by root scan");
    assert_ne!(before, revision(dir.path()));
}

#[test]
fn unmanaged_files_and_parent_state_do_not_change_revision() {
    let parent = package("");
    let child = parent.path().join("child");
    put(&child, "Bender.yml", "package: { name: child }\n");
    let before = revision(&child);
    for path in ["README", "unlisted.sv", ".git/config"] {
        put(&child, path, "not managed");
    }
    put(parent.path(), "Bender.lock", "parent");
    put(parent.path(), "Bender.local", "parent override");
    assert_eq!(before, revision(&child));
}

#[test]
fn copied_package_has_identical_revision() {
    let a = package("sources: [rtl.sv]\n");
    let b = package("sources: [rtl.sv]\n");
    for root in [a.path(), b.path()] {
        put(root, "rtl.sv", [0, 255, 13, 10]);
        put(root, "Bender.lock", "raw lock");
    }
    assert_eq!(revision(a.path()), revision(b.path()));
}

#[test]
fn manifest_comments_and_line_endings_are_significant() {
    let dir = package("");
    let before = revision(dir.path());
    put(dir.path(), "Bender.yml", "package:\r\n  name: example\r\n");
    assert_ne!(before, revision(dir.path()));
    put(
        dir.path(),
        "Bender.yml",
        "package:\n  name: example\n# comment\n",
    );
    assert_ne!(before, revision(dir.path()));
}

#[test]
fn missing_sources_includes_and_flists_fail_without_output() {
    for (source, code) in [
        ("sources: [missing.sv]\n", "SourceFileNotFound"),
        (
            "sources: { include_dirs: [missing], files: [] }\n",
            "IncludeDirNotFound",
        ),
        (
            "sources: { external_flists: [missing.f] }\n",
            "SourceFileNotFound",
        ),
    ] {
        let dir = package(source);
        fails(dir.path(), code);
    }
}

#[test]
fn escaping_and_absolute_declarations_are_rejected() {
    let parent = tempfile::tempdir().unwrap();
    put(parent.path(), "outside.sv", "outside");
    let child = parent.path().join("child");
    put(
        &child,
        "Bender.yml",
        "package: { name: child }\nsources: [../outside.sv]\n",
    );
    fails(&child, "PathOutsidePackage");
    put(&child, "inside.sv", "inside");
    put(
        &child,
        "Bender.yml",
        format!(
            "package: {{ name: child }}\nsources: [{}]\n",
            serde_json::to_string(&child.join("inside.sv")).unwrap()
        ),
    );
    fails(&child, "PathOutsidePackage");
}

#[cfg(unix)]
#[test]
fn symlinks_including_intermediate_and_dotdot_components_are_rejected() {
    use std::os::unix::fs::symlink;
    for source in ["link/a.sv", "link/../a.sv", "file.sv"] {
        let dir = package(&format!("sources: [{source}]\n"));
        put(dir.path(), "real/a.sv", "real");
        put(dir.path(), "a.sv", "root");
        symlink("real", dir.path().join("link")).unwrap();
        symlink("a.sv", dir.path().join("file.sv")).unwrap();
        fails(dir.path(), "SymlinkNotSupported");
    }
}

#[cfg(unix)]
#[test]
fn include_symlinks_and_special_files_are_rejected_but_internal_links_are_pruned() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let dir = package("export_include_dirs: ['.']\n");
    symlink("missing", dir.path().join(".bender")).unwrap();
    revision(dir.path());
    symlink("missing", dir.path().join("link")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
    fs::remove_file(dir.path().join("link")).unwrap();
    let _socket = UnixListener::bind(dir.path().join("socket")).unwrap();
    fails(dir.path(), "UnsupportedFileType");
}

#[cfg(unix)]
#[test]
fn non_utf8_include_file_is_rejected() {
    use std::os::unix::ffi::OsStringExt;
    let dir = package("export_include_dirs: ['.']\n");
    fs::write(
        dir.path().join(std::ffi::OsString::from_vec(vec![0xff])),
        b"data",
    )
    .unwrap();
    fails(dir.path(), "InvalidPathEncoding");
}

#[test]
fn golden_vectors_match_cli() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("content_revision/golden.json")).unwrap();
    for case in cases.as_array().unwrap() {
        // Windows cannot create control-character filenames. The byte encoder
        // still checks every vector in the platform-independent unit test.
        #[cfg(windows)]
        if case["files"]
            .as_object()
            .unwrap()
            .keys()
            .any(|path| path.chars().any(|c| c < ' '))
        {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        for (path, bytes) in case["files"].as_object().unwrap() {
            let bytes: Vec<u8> = bytes
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            put(dir.path(), path, bytes);
        }
        assert_eq!(
            revision(dir.path()).trim(),
            case["revision"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn engine_can_run_without_cli_or_diagnostics_initialization() {
    let dir = package(
        "sources:\n  files: [empty/*.sv]\n  include_dirs: [empty]\n  override_files: true\n",
    );
    fs::create_dir(dir.path().join("empty")).unwrap();
    let result = bender::content_revision::calculate(dir.path()).unwrap();
    assert_eq!(result.files.len(), 1);
    assert_eq!(format!("{}\n", result.revision), revision(dir.path()));
}

#[test]
fn metadata_changes_are_not_hashed_and_queries_preserve_mtime() {
    let dir = package("sources: [rtl.sv]\n");
    put(dir.path(), "rtl.sv", "rtl");
    let before = revision(dir.path());
    let path = dir.path().join("rtl.sv");
    let modified = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let stamp = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(before, revision(dir.path()));
    assert_eq!(stamp, fs::metadata(&path).unwrap().modified().unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        assert_eq!(before, revision(dir.path()));
    }
}

#[cfg(unix)]
#[test]
fn unreadable_files_fail_instead_of_being_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let dir = package("sources: [rtl.sv]\n");
    put(dir.path(), "rtl.sv", "rtl");
    let path = dir.path().join("rtl.sv");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_err() {
        fails(dir.path(), "SourceReadError");
    } else {
        eprintln!("Permission denial cannot be exercised by a privileged test user");
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
}

#[test]
fn missing_or_malformed_manifest_has_no_revision_output() {
    let dir = tempfile::tempdir().unwrap();
    fails(dir.path(), "ManifestNotFound");
    put(dir.path(), "Bender.yml", "not: [yaml");
    fails(dir.path(), "ManifestParseError");
}

#[test]
fn explicitly_declared_internal_files_are_rejected() {
    for path in [
        "Bender.local",
        ".git/config",
        ".bender/cache",
        "checkout/file",
    ] {
        let dir = package(&format!(
            "sources: [{path}]\nworkspace: {{ checkout_dir: checkout }}\n"
        ));
        put(dir.path(), path, "internal");
        fails(dir.path(), "ExcludedManagedPath");
    }
}

#[test]
fn empty_include_directories_and_locale_do_not_change_identity() {
    let dir = package("export_include_dirs: [include]\n");
    fs::create_dir(dir.path().join("include")).unwrap();
    let before = revision(dir.path());
    fs::create_dir_all(dir.path().join("include/empty/nested")).unwrap();
    assert_eq!(before, revision(dir.path()));
    let out = cargo_bin_cmd!()
        .arg("-d")
        .arg(dir.path())
        .arg("revision")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, before.as_bytes());
}

#[test]
fn source_renames_and_manifest_order_change_identity() {
    let dir = package("sources: [a.sv, b.sv]\n");
    put(dir.path(), "a.sv", "same");
    put(dir.path(), "b.sv", "same");
    let before = revision(dir.path());
    put(
        dir.path(),
        "Bender.yml",
        "package: { name: example }\nsources: [b.sv, a.sv]\n",
    );
    let reordered = revision(dir.path());
    assert_ne!(before, reordered);
    fs::rename(dir.path().join("a.sv"), dir.path().join("c.sv")).unwrap();
    put(
        dir.path(),
        "Bender.yml",
        "package: { name: example }\nsources: [b.sv, c.sv]\n",
    );
    assert_ne!(reordered, revision(dir.path()));
}

#[test]
fn ordinary_source_commands_still_expand_external_flists() {
    let dir = package("sources:\n  files: []\n  external_flists: [files.f]\n");
    put(dir.path(), "files.f", "rtl.sv\n+incdir+include\n");
    put(dir.path(), "rtl.sv", "module top; endmodule\n");
    put(dir.path(), "include/defs.svh", "// header\n");
    put(dir.path(), "Bender.lock", "packages: {}\n");
    let out = cargo_bin_cmd!()
        .arg("-d")
        .arg(dir.path())
        .args(["script", "flist-plus"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let script = String::from_utf8(out.stdout).unwrap();
    assert!(script.contains("rtl.sv"));
    assert!(script.contains("+incdir+"));
    assert!(!script.contains("files.f"));
}

#[cfg(unix)]
#[test]
fn manifest_lock_and_internal_include_links_follow_boundary_rules() {
    use std::os::unix::fs::symlink;
    let dir = package("");
    put(dir.path(), "real.yml", "package: { name: example }\n");
    fs::remove_file(dir.path().join("Bender.yml")).unwrap();
    symlink("real.yml", dir.path().join("Bender.yml")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
    fs::remove_file(dir.path().join("Bender.yml")).unwrap();
    put(dir.path(), "Bender.yml", "package: { name: example }\n");
    symlink("absent", dir.path().join("Bender.lock")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
    fs::remove_file(dir.path().join("Bender.lock")).unwrap();
    let alias_parent = tempfile::tempdir().unwrap();
    let alias = alias_parent.path().join("alias");
    symlink(dir.path(), &alias).unwrap();
    assert_eq!(revision(dir.path()), revision(&alias));
}

#[test]
fn git_initialization_and_commits_do_not_change_identity() {
    use std::process::Command;
    let dir = package("");
    let before = revision(dir.path());
    for args in [
        vec!["init", "-q"],
        vec!["add", "Bender.yml"],
        vec![
            "-c",
            "user.name=Revision Test",
            "-c",
            "user.email=revision@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-qm",
            "Initial package",
        ],
    ] {
        let out = Command::new("git")
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(before, revision(dir.path()));
    }
}

#[test]
fn flist_boundaries_and_inactive_targets() {
    for (input, error) in [
        ("../outside.sv", "PathOutsidePackage"),
        ("/absolute.sv", "PathOutsidePackage"),
        ("child/rtl.sv", "OverlappingPackageContent"),
        ("+incdir+child", "OverlappingPackageContent"),
        (".git/internal", "ExcludedManagedPath"),
    ] {
        let dir = package("sources: { external_flists: [files.f] }\n");
        put(dir.path(), "files.f", input);
        put(dir.path(), "child/Bender.yml", "package: { name: child }");
        put(dir.path(), "child/rtl.sv", "");
        put(dir.path(), ".git/internal", "");
        fails(dir.path(), error);
    }
    let dir = package("sources:\n - target: never\n   external_flists: [files.f]\n");
    put(dir.path(), "files.f", "rtl.sv");
    put(dir.path(), "rtl.sv", "before");
    let before = revision(dir.path());
    assert_eq!(run(dir.path(), &["-t", "other"]).stdout, before.as_bytes());
    put(dir.path(), "rtl.sv", "after");
    assert_ne!(before, revision(dir.path()));
}

#[cfg(unix)]
#[test]
fn flist_parser_uses_relative_environment_paths_and_existing_dialect() {
    let dir = package("sources: { external_flists: [lists/files.f] }\n");
    put(
        dir.path(),
        "lists/files.f",
        "$REV_TEST_RTL\n+incdir+$REV_TEST_INC\n+unknown+missing.sv\n",
    );
    put(dir.path(), "rtl.sv", "rtl");
    put(dir.path(), "include/header.svh", "header");
    let out = cargo_bin_cmd!()
        .arg("-d")
        .arg(dir.path())
        .args(["revision", "--files"])
        .env("REV_TEST_RTL", "../rtl.sv")
        .env("REV_TEST_INC", "../include")
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.stdout,
        b"Bender.yml\ninclude/header.svh\nlists/files.f\nrtl.sv\n"
    );
    let out = cargo_bin_cmd!()
        .arg("-d")
        .arg(dir.path())
        .arg("revision")
        .env("REV_TEST_RTL", dir.path().join("rtl.sv"))
        .env("REV_TEST_INC", "../include")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    put(dir.path(), "lists/files.f", "-f nested.f");
    put(dir.path(), "lists/nested.f", "not-expanded.sv");
    // Existing parser treats '-f' as a source filename, not a recursive directive.
    fails(dir.path(), "SourceFileNotFound");
    put(dir.path(), "lists/-f", "");
    assert_eq!(
        run(dir.path(), &["--files"]).stdout,
        b"Bender.yml\nlists/-f\nlists/files.f\nlists/nested.f\n"
    );
}

#[cfg(unix)]
#[test]
fn flist_links_and_special_files_are_rejected_before_reading() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let dir = package("sources: { external_flists: [files.f] }\n");
    put(dir.path(), "real.f", "");
    symlink("real.f", dir.path().join("files.f")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
    fs::remove_file(dir.path().join("files.f")).unwrap();
    let socket = UnixListener::bind(dir.path().join("files.f")).unwrap();
    fails(dir.path(), "UnsupportedFileType");
    drop(socket);
    fs::remove_file(dir.path().join("files.f")).unwrap();
    put(dir.path(), "files.f", "link.sv");
    symlink("real.f", dir.path().join("link.sv")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
    put(dir.path(), "files.f", "+incdir+linkdir");
    symlink(".", dir.path().join("linkdir")).unwrap();
    fails(dir.path(), "SymlinkNotSupported");
}
