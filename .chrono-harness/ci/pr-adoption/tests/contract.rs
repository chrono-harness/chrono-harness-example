use std::{fs, os::unix::fs::symlink, path::PathBuf, process::Command};

#[allow(dead_code, unexpected_cfgs)]
#[path = "../src/policy.rs"]
mod policy;

#[test]
fn command_output_preserves_non_lf_bytes_and_exact_failure_codes() {
    for status in 0..=u8::MAX {
        let expected = if status == 0 { Ok(()) } else { Err(status) };
        assert_eq!(policy::check(status), expected);
    }
    for (input, expected) in [
        (b"".as_slice(), b"".as_slice()),
        (b"\n\n", b""),
        (b"line\r\n", b"line\r"),
        (b"first\nlast\n\n", b"first\nlast"),
        (b"\xff\0", b"\xff\0"),
    ] {
        assert_eq!(policy::substitution(input.to_vec()), expected);
        let mut document = expected.to_vec();
        document.push(b'\n');
        assert_eq!(policy::document(input.to_vec()), document);
    }
}

#[test]
fn original_paths_and_failing_operations() {
    let cases = [
        ("normal", 0),
        ("fallback", 0),
        ("mismatch", 1),
        ("wrong-parent", 1),
        ("pr-fail", 23),
        ("pipe-fail", 14),
        ("db-fail", 1),
        ("run-fail", 6),
    ];
    for (case, expected) in cases {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("chrono-adoption-{}-{case}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        for name in [
            "mise", "shasum", "git", "gh", "jq", "release", "sqlite3", "mktemp", "mkdir", "unlink",
            "rmdir",
        ] {
            symlink(env!("CARGO_BIN_EXE_adoption-test-command"), bin.join(name)).unwrap();
        }
        for explicit in [false, true] {
            let mut run = Command::new(env!("CARGO_BIN_EXE_example-pr-adoption"));
            run.arg(".chrono-harness/ci/pr-adoption.sh")
                .env_clear()
                .env("PATH", &bin)
                .env("ADOPTION_CASE", &root)
                .env("SCENARIO", case)
                .env("RUNNER_OS", "Linux")
                .env("RUNNER_ARCH", "X64")
                .env("GITHUB_SHA", "candidate")
                .env("GITHUB_EVENT_NAME", "pull_request")
                .env("GITHUB_EVENT_PATH", "event.json")
                .env("GITHUB_REPOSITORY", "example/host")
                .current_dir(&root);
            if explicit {
                run.arg(PathBuf::from("pin with spaces"))
                    .arg(bin.join("release"));
            }
            let out = run.output().unwrap();
            assert_eq!(
                out.status.code(),
                Some(expected),
                "{case}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let calls = fs::read_to_string(root.join("calls")).unwrap();
            let stdout = String::from_utf8(out.stdout).unwrap();
            let stderr = String::from_utf8(out.stderr).unwrap();
            assert_eq!(calls.starts_with("mise which "), !explicit);
            assert!(
                !root.join("temp").exists(),
                "{case} left the database fixture"
            );
            match case {
                "normal" | "fallback" => {
                    assert!(stdout.contains("Verified candidate candidate for PR #9"));
                    assert!(
                        stdout.contains("Reading push run 81")
                            && stdout.contains("Reading pull_request run 82")
                    );
                    assert!(
                        calls.contains("sqlite3 ")
                            && calls.contains("unlink ")
                            && calls.contains("rmdir ")
                    );
                    assert_eq!(calls.contains("state=closed"), case == "fallback");
                    assert!(stderr.is_empty());
                }
                "mismatch" => {
                    assert!(!calls.contains("git "));
                    assert!(stderr.contains("has sha256:matched, expected sha256:wrong"));
                }
                "wrong-parent" => assert!(!calls.contains("release pr-reminders")),
                "pr-fail" => {
                    assert_eq!(stderr, "{\"pr\":9}\n{\"oid\":\"observed\"}\n");
                    assert!(!calls.contains("release pr-watch"));
                }
                "pipe-fail" => {
                    assert!(stdout.ends_with("false\n"));
                    assert!(!calls.contains("gh api"));
                }
                "db-fail" => assert!(!calls.contains("release run-watch")),
                "run-fail" => assert!(!calls.contains("event=pull_request")),
                _ => unreachable!(),
            }
            fs::remove_file(root.join("calls")).unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }
}
