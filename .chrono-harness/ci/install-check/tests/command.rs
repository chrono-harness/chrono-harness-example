use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

fn alias(root: &Path, name: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_installer-test-command"));
    command
        .arg0(format!("bin/{name}"))
        .current_dir(root)
        .env_clear()
        .env("MISE_DATA_DIR", "tool dir")
        .env("TEST_OS", "Example OS")
        .env("TEST_ARCH", "custom")
        .env("INSTALL_CALLS", root.join("calls"));
    command
}

#[test]
fn exact_flags_dispatch_and_preserve_recorded_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (name, args, code, expected) in [
        ("uname", &["-s"][..], 0, "Example OS\n"),
        ("uname", &["-m"], 0, "custom\n"),
        ("uname", &["-a"], 1, ""),
        ("uname", &["-s", "-m"], 1, ""),
        ("dirname", &["--", "a b/file"], 0, "a b\n"),
        ("mise", &["which", "verus"], 0, "tool dir/verus\n"),
        (
            "mise",
            &["exec", "--", "rustup", "which", "cargo"],
            0,
            "tool dir/cargo\n",
        ),
        ("mise", &["exec", "--", "rustup", "which", "other"], 1, ""),
        ("mise", &[], 1, ""),
        ("curl", &["-fsSL", "url", "--", "path"], 1, ""),
        ("unknown", &["which"], 1, ""),
    ] {
        let result = alias(root, name).args(args).output().unwrap();
        assert_eq!(result.status.code(), Some(code), "{name} {args:?}");
        assert_eq!(result.stdout, expected.as_bytes());
        assert!(result.stderr.is_empty());
    }
    assert!(!root.join("calls").exists());
    let curl = alias(root, "curl")
        .args(["-fsSL", "url", "-o", "file"])
        .output()
        .unwrap();
    assert_eq!(curl.status.code(), Some(6));
    assert_eq!(fs::read(root.join("calls")).unwrap(), b"url\n");
    assert!(!root.join("file").exists());
}

#[test]
fn installation_records_and_copies_only_the_requested_recipe() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let log = root.join("calls");
    let recipe = root.join("copy");
    let install = || {
        alias(root, "mise")
            .env("INSTALL_RECIPE", &recipe)
            .args(["install", "rust", "http:verus"])
            .output()
            .unwrap()
    };
    assert!(install().status.success());
    assert!(!recipe.exists());
    fs::write(root.join("mise.toml"), b"original\n").unwrap();
    assert!(install().status.success());
    assert_eq!(fs::read(&recipe).unwrap(), b"original\n");
    assert_eq!(
        fs::read(&log).unwrap(),
        b"rust http:verus\nrust http:verus\n"
    );
    let output = alias(root, "mise").arg("install").output().unwrap();
    assert!(output.status.success());
    assert_eq!(fs::read(&log).unwrap(), b"tool dir");
}

#[test]
fn link_replacement_requires_existing_entry_and_exact_option() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let replace = |flag| {
        alias(root, "ln")
            .args([flag, "target", "link"])
            .output()
            .unwrap()
    };
    let missing = replace("-sfn");
    assert_eq!(missing.status.code(), Some(1));
    assert!(!missing.stderr.is_empty());
    let link = root.join("link");
    fs::write(&link, b"previous").unwrap();
    assert_eq!(replace("-sf").status.code(), Some(1));
    assert_eq!(fs::read(&link).unwrap(), b"previous");
    assert!(replace("-sfn").status.success());
    assert_eq!(fs::read_link(link).unwrap(), Path::new("target"));
}
