use std::{fs, os::unix::fs::symlink, path::PathBuf, process::Command};

#[allow(dead_code, unexpected_cfgs)]
#[path = "../src/policy.rs"]
mod policy;

#[allow(dead_code, unexpected_cfgs, unused_imports)]
#[path = "../src/process.rs"]
mod process;

#[test]
fn candidate_and_launch_failures_do_not_run_later_steps() {
    assert_eq!(process::entry::<u8, _>(None, |_| panic!()), 2);
    assert_eq!(process::entry(Some(19), |value| value), 19);
    assert_eq!(
        process::release(true, Some("other"), || Ok("mise"), || panic!()),
        Ok("mise")
    );
    assert_eq!(
        process::release(false, None::<u8>, || panic!(), || ()),
        Err(1)
    );
    assert_eq!(
        process::release(false, Some(17), || panic!(), || panic!()),
        Ok(17)
    );
    assert_eq!(
        process::candidate("abcd", "abc", || panic!(), || panic!()),
        Err(1)
    );
    assert_eq!(
        process::candidate("abc", "abc", || Err(7), || panic!()),
        Err(7)
    );
    assert_eq!(
        process::candidate("abc", "abc", || Ok("push".into()), || panic!()),
        Ok(())
    );
    assert_eq!(
        process::candidate("abc", "abc", || Ok("pull_request".into()), || Err(9)),
        Err(9)
    );
    assert_eq!(process::revision("head", "head"), Ok(()));
    assert_eq!(process::revision("Head", "head"), Err(1));
    assert_eq!(process::run_row("42", ""), Err(1));
    assert_eq!(process::run_row("42", "head"), Ok(()));
    assert_eq!(process::landed("9", "head", ""), Err(1));
    assert_eq!(process::landed("9", "head", "merge"), Ok(()));
}

#[test]
fn installed_client_observations_are_exact() {
    let selected = |os, arch| process::platform_name(policy::platform(os, arch));
    assert_eq!(selected("Linux", "X64"), Ok("linux-x64"));
    assert_eq!(selected("macOS", "ARM64"), Ok("macos-arm64"));
    assert_eq!(selected("Linux", "ARM64"), Err(1));
    assert_eq!(selected("macOS", "X64"), Err(1));
    assert_eq!(policy::stale_prefix(Some('0')), b'1');
    assert_eq!(policy::stale_prefix(Some('f')), b'0');
    assert_eq!(process::stale_status(4), Ok(()));
    assert_eq!(process::stale_status(0), Err(1));
    assert_eq!(process::remaining_reminders("3"), Ok(()));
    assert_eq!(process::remaining_reminders("3,4"), Err(1));
}

#[test]
fn failed_pull_reports_diagnostics_and_retains_the_exit_code() {
    let failed = process::reply(Err(23));
    assert!(failed.stdout.is_empty());
    assert_eq!(
        process::pull_status(failed.status, || Ok(()), || panic!()),
        Err(23)
    );
    assert_eq!(process::pull_status(23, || Err(4), || panic!()), Err(4));
    assert_eq!(process::pull_status(0, || panic!(), || Err(5)), Err(5));
    let mut missing = false;
    assert!(process::receipts::<u8, _, _>(None, |_| panic!(), || panic!()).is_empty());
    assert!(process::receipts::<u8, _, _>(Some(None), |_| panic!(), || missing = true).is_empty());
    assert!(missing);
    assert_eq!(
        process::receipts(Some(Some(13)), |row| vec![row], || panic!()),
        vec![13]
    );
}

#[test]
fn only_unlinked_or_absent_databases_allow_directory_removal() {
    assert_eq!(process::cleanup(None::<u8>, |_| panic!()), Ok(()));
    assert_eq!(process::cleanup(Some(15), |code| Err(code)), Err(15));
    assert_eq!(
        process::remove_fixture(true, || Err(12), || panic!()),
        Err(12)
    );
    assert_eq!(
        process::remove_fixture(false, || panic!(), || Err(3)),
        Err(3)
    );
    assert_eq!(process::remove_fixture(true, || Ok(()), || Err(6)), Err(6));
}

#[test]
fn capture_distinguishes_inherited_empty_and_binary_input() {
    let no_input = process::capture(3, None, |arg| arg, |_, _| panic!("unexpected pipe"));
    assert_eq!(no_input, 3);
    for input in [b"".as_slice(), b"\0\xff\n"] {
        let actual = process::capture(
            "child",
            Some(input),
            |_| panic!("unexpected inherited input"),
            |arg, bytes| (arg, bytes),
        );
        assert_eq!(actual, ("child", input));
    }
}

#[test]
fn a_failed_wait_still_joins_the_input_writer() {
    use std::cell::Cell;
    for (wait, write, expected) in [
        (Err("wait"), Err("write"), Err("wait")),
        (Err("wait"), Ok(()), Err("wait")),
        (Ok(7), Err("write"), Err("write")),
        (Ok(7), Err("pipe"), Ok(7)),
        (Ok(9), Ok(()), Ok(9)),
    ] {
        let stage = Cell::new(0);
        let actual = process::wait_and_join(
            || {
                assert_eq!(stage.replace(1), 0);
                wait
            },
            || {
                assert_eq!(stage.replace(2), 1);
                write
            },
            |error| {
                assert_eq!(stage.get(), 2);
                *error == "pipe"
            },
        );
        assert_eq!(stage.get(), 2);
        assert_eq!(actual, expected);
    }
}

#[test]
fn pipeline_preserves_the_consumer_bytes_and_the_correct_failure() {
    let second = |status| process::Reply {
        status,
        stdout: b"\xff\n".to_vec(),
    };
    for (first, last, status) in [(0, 0, 0), (9, 0, 9), (0, 14, 14), (9, 14, 14)] {
        let reply = process::pipeline(Ok(first), Ok(second(last))).unwrap();
        assert_eq!(reply.status, status);
        assert_eq!(reply.stdout, b"\xff\n");
    }
    let missing = process::pipeline(Ok(5), Err(127)).unwrap();
    assert_eq!(missing.status, 127);
    assert!(missing.stdout.is_empty());
    assert_eq!(process::pipeline(Err(8), Err(127)).err(), Some(8));
    assert_eq!(process::pipeline(Err(8), Ok(second(0))).err(), Some(8));
}

#[test]
fn pipeline_reaps_only_started_processes_even_on_consumer_failure() {
    use std::cell::Cell;
    let consumed = Cell::new(false);
    let result = process::connect(
        Ok(("child", "pipe")),
        "eof",
        |source| {
            assert_eq!(source, "pipe");
            consumed.set(true);
            Err(126)
        },
        |child| {
            assert!(consumed.get());
            assert_eq!(child, "child");
            Err(8)
        },
    );
    assert_eq!(result.err(), Some(8));
    for status in [0, 14] {
        let reply = process::connect(
            Err(127),
            "eof",
            |source| {
                assert_eq!(source, "eof");
                Ok(process::Reply {
                    status,
                    stdout: vec![9],
                })
            },
            |_: ()| panic!("no producer to wait for"),
        )
        .unwrap();
        assert_eq!(reply.status, if status == 0 { 127 } else { 14 });
        assert_eq!(reply.stdout, [9]);
    }
    let both = process::connect(Err(127), (), |_| Err(126), |_: ()| panic!());
    assert_eq!(both.err(), Some(126));
}

#[test]
fn setup_preserves_unknown_or_unrelated_directories() {
    let id = Some((7, 123));
    for (mkdir, created, current, expected) in [
        (Ok(()), id, id, false),
        (Err(127), None, None, false),
        (Err(127), None, id, false),
        (Err(127), id, None, false),
        (Err(127), id, Some((8, 123)), false),
        (Err(127), id, Some((7, 124)), false),
        (Err(127), id, id, true),
    ] {
        let mut removed = false;
        let status = process::finish_setup(
            mkdir,
            created,
            || current,
            |observed| {
                assert_eq!(observed, id);
                removed = true;
            },
        );
        assert_eq!(status, mkdir);
        assert_eq!(removed, expected);
    }
}

#[test]
fn cleanup_and_missing_environment_keep_original_diagnostics() {
    assert_eq!(process::final_status(Err(23), Err(6)), 6);
    assert_eq!(process::final_status(Err(23), Ok(())), 23);
    assert_eq!(process::final_status(Ok(()), Err(6)), 6);
    assert_eq!(process::final_status(Ok(()), Ok(())), 0);
    assert_eq!(process::required_value(Some(""), || panic!()), Ok(""));
    let mut reported = false;
    assert_eq!(
        process::required_value::<u8, _>(None, || reported = true),
        Err(1)
    );
    assert!(reported);
}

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
fn termination_and_start_diagnostics_keep_shell_status() {
    use policy::{shell_exit, start_failure};
    assert_eq!(shell_exit(Some(13), Some(9)), 13);
    assert_eq!(shell_exit(None, Some(9)), 137);
    assert_eq!(shell_exit(None, None), 129);
    assert_eq!(start_failure(true, false, true), (127, "command not found"));
    assert_eq!(
        start_failure(true, false, false),
        (127, "No such file or directory")
    );
    assert_eq!(start_failure(false, true, true), (126, "Permission denied"));
    assert_eq!(
        start_failure(false, false, false),
        (1, "could not start command")
    );
}

#[test]
fn waited_output_has_priority_over_writer_errors() {
    use policy::joined_output;
    let failed = Some(("writer", false));
    let broken_pipe = Some(("reader closed", true));
    assert_eq!(joined_output(Err::<u8, _>("wait"), failed), Err("wait"));
    assert_eq!(joined_output(Ok(7), failed), Err("writer"));
    assert_eq!(joined_output(Ok(7), broken_pipe), Ok(7));
    assert_eq!(joined_output::<_, &str>(Ok(7), None), Ok(7));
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
        ("missing-env", 1),
        ("missing-file", 1),
        ("missing-producer", 127),
        ("missing-consumer", 127),
        ("missing-mkdir", 127),
        ("replaced-root", 21),
        ("nonempty-root", 22),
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
            if matches!(
                (case, name),
                ("missing-file", "release")
                    | ("missing-producer", "gh")
                    | ("missing-consumer", "jq")
                    | ("missing-mkdir", "mkdir")
            ) {
                continue;
            }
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
            if case == "missing-env" {
                run.env_remove("GITHUB_EVENT_PATH");
            }
            if case == "missing-consumer" {
                run.env("GITHUB_EVENT_NAME", "push");
            }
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
            if case == "replaced-root" {
                fs::remove_dir(root.join("original")).unwrap();
                fs::remove_dir(root.join("temp")).unwrap();
            }
            if case == "nonempty-root" {
                assert_eq!(fs::read(root.join("temp/keep")).unwrap(), b"untouched");
                fs::remove_file(root.join("temp/keep")).unwrap();
                fs::remove_dir(root.join("temp")).unwrap();
            }
            assert!(
                !root.join("temp").exists(),
                "{case} left the database fixture, status {:?}, stderr {stderr}",
                out.status.code()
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
                "missing-env" => {
                    assert!(stderr.contains("line 25: GITHUB_EVENT_PATH: unbound variable"));
                    assert!(!calls.contains("jq "));
                }
                "missing-file" => {
                    assert!(stderr.contains("line 17: "));
                    assert!(stderr.contains("/bin/release: No such file or directory"));
                    assert!(!calls.contains("shasum "));
                }
                "missing-producer" => {
                    assert!(stderr.contains("line 35: gh: command not found"));
                    assert!(calls.contains("jq -r --arg commit base"));
                    assert!(!calls.contains("release pr-status"));
                }
                "missing-consumer" => {
                    assert!(stderr.contains("line 32: jq: command not found"));
                    assert!(!calls.contains("gh api"));
                }
                "replaced-root" | "nonempty-root" => {
                    assert!(!calls.contains("rmdir ") && !calls.contains("sqlite3 "));
                }
                "missing-mkdir" => {
                    assert!(stderr.contains("line 93: mkdir: command not found"));
                    assert!(!calls.contains("sqlite3 "));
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
