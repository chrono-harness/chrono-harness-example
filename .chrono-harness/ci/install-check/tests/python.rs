use super::*;
use std::process::ExitStatus;

pub(super) fn output(cmd: &Command) -> std::io::Result<Output> {
    assert_eq!(cmd.get_program(), "/bin/sh");
    let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
    let vars: BTreeMap<_, _> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_str().unwrap(), v.unwrap().to_str().unwrap()))
        .collect();
    let root = Path::new(vars["HOME"]);
    let log = Path::new(vars["INSTALL_CALLS"]);
    let checkout = root.join("checkout");
    let bins = checkout.join(".chrono-harness/bin");
    assert_eq!(cmd.get_current_dir(), Some(checkout.as_path()));
    assert_eq!(Path::new(vars["PATH"]), root.join("commands"));
    let reply = |code, message: &str| {
        Ok(Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: vec![],
            stderr: message.as_bytes().to_vec(),
        })
    };
    match args.as_slice() {
        ["storage" | "wrong-link"] => {
            if vars.len() == 4 {
                assert!(
                    vars.values()
                        .any(|v| Path::new(v) == root.join("points-inside/tools"))
                );
                return reply(2, "");
            }
            let outside = Path::new(vars["CHRONO_EXAMPLE_INSTALL_ROOT"]);
            assert_eq!(Path::new(vars["MISE_DATA_DIR"]), checkout.join("tools"));
            fs::write(log, outside.as_os_str().as_encoded_bytes())?;
            fs::create_dir_all(&bins)?;
            let target = if args[0] == "storage" {
                outside
            } else {
                &checkout
            };
            symlink(target.join("chrono-worktree"), bins.join("chrono-worktree"))?;
            reply(0, "")
        }
        ["manager" | "unexpected-fetch"] => {
            assert_eq!(vars["RUNNER_TEMP"], vars["HOME"]);
            if !vars.contains_key("GITHUB_ACTIONS") {
                if args[0] == "unexpected-fetch" {
                    fs::write(log, "curl")?;
                }
                return reply(1, "Install mise");
            }
            assert_eq!(vars["GITHUB_ACTIONS"], "true");
            let asset = match (vars["TEST_OS"], vars["TEST_ARCH"]) {
                ("Darwin", "arm64") => "macos-arm64",
                ("Linux", "x86_64") => "linux-x64",
                ("Linux", "arm64") => return reply(1, "Unsupported runner platform"),
                other => panic!("unexpected platform {other:?}"),
            };
            fs::write(log, format!("/mise-v2026.11.12-{asset}"))?;
            reply(6, "")
        }
        ["scope" | "corrupt", flags @ ..] => {
            let target = Path::new(vars["CHRONO_EXAMPLE_INSTALL_ROOT"]);
            let link = bins.join("verus");
            if !vars.contains_key("GITHUB_JOB") {
                assert!(flags.is_empty());
                assert!(!vars.contains_key("GITHUB_ACTIONS"));
                fs::write(log, "rust\nhttp:verus http:chrono-ci http:chrono-pr\n")?;
                for name in ["verus", "chrono-ci"] {
                    fs::remove_file(bins.join(name))?;
                    symlink(target.join(name), bins.join(name))?;
                }
                return reply(0, "");
            }
            assert_eq!(vars["GITHUB_ACTIONS"], "true");
            match (
                vars["CHRONO_CI_PR_EXECUTABLE"],
                vars["CHRONO_CI_EXECUTABLE"],
            ) {
                ("", _) => return reply(1, "missing fixed chrono-pr"),
                (_, "") => return reply(1, "missing fixed chrono-ci"),
                (pr, ci) if pr == ci => return reply(1, "Invalid verified chrono-ci path"),
                _ => (),
            }
            match (vars["GITHUB_JOB"], flags) {
                ("different_name", ["--with-rust" | "--with-rust=true"]) => {
                    fs::write(log, "rust\nhttp:verus")?
                }
                ("", ["--with-rust=false"]) => fs::write(log, "http:verus")?,
                ("detect" | "aggregate", []) => {
                    fs::write(log, "http:verus")?;
                    return reply(1, "already exists");
                }
                ("unit_harness", []) => {
                    fs::write(log, "http:verus")?;
                    for (key, path) in &vars {
                        if key.ends_with("_EXECUTABLE") {
                            symlink(path, bins.join(Path::new(path).file_name().unwrap()))?;
                        }
                    }
                    let pin = fs::read_to_string(
                        checkout.join(".config/mise/conf.d/chrono-harness.toml"),
                    )?;
                    let staged = pin.replace(
                        "tool-linux-x86_64",
                        "tool-linux-x86_64?request=example-mise.A",
                    );
                    fs::write(
                        vars["INSTALL_RECIPE"],
                        if args[0] == "scope" { staged } else { pin },
                    )?;
                    symlink(target.join("verus"), link)?;
                }
                other => panic!("unexpected job or flags {other:?}"),
            }
            reply(0, "")
        }
        _ => panic!("unexpected installer arguments {args:?}"),
    }
}

#[pyfunction]
fn examples(key: &str) -> &'static str {
    assert_eq!(key, "adoption_examples");
    r#"[["rule","yes",true],["rule","no",false]]"#
}

#[pyfunction]
fn require(namespace: &str, rule: &str, value: &str, label: &str) -> PyResult<()> {
    assert_eq!((namespace, rule, label), ("adoption", "rule", "rule"));
    match value {
        "yes" => Ok(()),
        "no" => Err(PyValueError::new_err("rule")),
        _ => panic!("unexpected example"),
    }
}

#[test]
fn candidate_module_accepts_the_recorded_effects_and_rejects_bad_observations() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let module = PyModule::new(py, "install_check")?;
        install_check(&module)?;
        let case = py.import("unittest")?.getattr("TestCase")?.call0()?;
        let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        module.call_method1("storage", (&case, "storage", &entry))?;
        module.call_method1("missing_manager", ("manager", &entry))?;
        module.call_method1("rust_scope", ("scope", &entry))?;
        module.call_method1(
            "adoption",
            (
                &case,
                wrap_pyfunction!(examples, py)?,
                wrap_pyfunction!(require, py)?,
            ),
        )?;
        for (result, expected) in [
            (
                module.call_method1("storage", (&case, "wrong-link", &entry)),
                "wrong worktree link",
            ),
            (
                module.call_method1("missing_manager", ("unexpected-fetch", &entry)),
                "attempted a download outside Actions",
            ),
            (
                module.call_method1("rust_scope", ("corrupt", &entry)),
                "incorrect staged release recipe",
            ),
        ] {
            let error = result.unwrap_err();
            assert!(error.is_instance_of::<PyAssertionError>(py));
            assert_eq!(error.value(py).to_string(), expected);
        }
        Ok(())
    })
    .unwrap();
}

#[pyclass]
struct Context {
    enter_error: bool,
    exit_error: bool,
    suppress: bool,
    exits: usize,
    original: Option<Py<PyAny>>,
}

#[pymethods]
impl Context {
    fn __enter__(&self) -> PyResult<()> {
        if self.enter_error {
            return Err(PyValueError::new_err("enter"));
        }
        Ok(())
    }

    fn __exit__(
        &mut self,
        _kind: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
        _trace: &Bound<'_, PyAny>,
    ) -> PyResult<bool> {
        self.exits += 1;
        self.original = Some(value.clone().unbind());
        if self.exit_error {
            return Err(PyValueError::new_err("exit"));
        }
        Ok(self.suppress)
    }
}

#[test]
fn subtests_enter_once_and_respect_python_suppression() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        for (enter_error, fail, suppress, exit_error, expected) in [
            (true, false, false, false, Some("enter")),
            (false, false, false, false, None),
            (false, true, false, false, Some("body")),
            (false, true, true, false, None),
            (false, false, false, true, Some("exit")),
            (false, true, true, true, Some("exit")),
        ] {
            let ctx = Bound::new(
                py,
                Context {
                    enter_error,
                    exit_error,
                    suppress,
                    exits: 0,
                    original: None,
                },
            )?;
            let mut called = false;
            let result = subtest(ctx.as_any().clone(), || {
                called = true;
                if fail {
                    Err(PyValueError::new_err("body"))
                } else {
                    Ok(())
                }
            });
            let state = ctx.borrow();
            assert_eq!(called, !enter_error);
            assert_eq!(state.exits, usize::from(!enter_error));
            if let Some(original) = &state.original {
                assert_eq!(original.bind(py).is_none(), !fail);
            }
            let error = result.err();
            assert_eq!(
                error.as_ref().map(|e| e.value(py).to_string()).as_deref(),
                expected
            );
            if expected == Some("body") {
                assert!(
                    error
                        .unwrap()
                        .value(py)
                        .is(state.original.as_ref().unwrap().bind(py))
                );
            }
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn termination_and_diagnostic_observations_use_the_original_output() {
    assert_eq!(order::termination(None, None), None);
    assert_eq!(order::termination(Some(0), Some(9)), Some(0));
    assert_eq!(order::termination(None, Some(1)), Some(-1));
    assert_eq!(order::termination(None, Some(i32::MIN)), Some(2147483648));
    assert_eq!(order::require_status(0, 0, |_, _| panic!()), Ok::<(), ()>(()));
    assert_eq!(order::require_status(1, 1, |a, b| (a, b)), Ok(()));
    assert_eq!(order::require_status(-9, 0, |a, b| (a, b)), Err((-9, 0)));
    assert_eq!(order::require_status(0, 1, |a, b| (a, b)), Err((0, 1)));
    Python::initialize();
    Python::attach(|py| {
        for (raw, expected) in [(0, 0), (6 << 8, 6), (9, -9)] {
            let out = Output {
                status: ExitStatus::from_raw(raw),
                stdout: b"accepted".to_vec(),
                stderr: b"download failed".to_vec(),
            };
            assert_eq!(status(&out), expected);
            assert!(status_is(&out, expected).is_ok());
            assert!(
                status_is(&out, expected + 1)
                    .unwrap_err()
                    .is_instance_of::<PyAssertionError>(py)
            );
            assert!(diagnostic(&out, "failed").is_ok());
            assert!(diagnostic(&out, "accepted").is_err());
        }
    });
}

#[test]
fn storage_and_download_observations_stop_after_the_first_failure() {
    use std::cell::Cell;
    for failure in 0..=4 {
        let next = Cell::new(0);
        let step = |n| {
            assert_eq!(n, next.replace(n + 1));
            if n == failure { Err(n) } else { Ok(()) }
        };
        let stored = order::external_storage(
            |expected| {
                assert_eq!(expected, 0);
                step(0)
            },
            || step(1),
            || step(2),
            || step(3),
        );
        assert_eq!(next.replace(0), (failure + 1).min(4));
        assert_eq!(stored.err(), (failure < 4).then_some(failure));
        let refused = order::no_download(
            |expected| {
                assert_eq!(expected, 1);
                step(0)
            },
            || step(1),
            || step(2),
        );
        assert_eq!(next.get(), (failure + 1).min(3));
        assert_eq!(refused.err(), (failure < 3).then_some(failure));
    }
}

#[test]
fn stage_detection_only_matches_the_installer_prefix() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
    let f = Fixture::new(PathBuf::new(), &entry, &[]).unwrap();
    fs::create_dir(f.root.join("example-mise")).unwrap();
    assert!(!f.staged().unwrap());
    fs::create_dir(f.root.join("example-mise.123")).unwrap();
    assert!(f.staged().unwrap());
}

#[test]
fn rust_batch_and_storage_require_all_observations() {
    assert!(order::installation_order(false, 1, false, true));
    assert!(order::installation_order(true, 2, true, true));
    assert!(!order::installation_order(true, 2, true, false));
    assert!(!order::installation_order(false, 2, false, true));
    assert!(order::storage_rejected(2, false, false));
    assert!(!order::storage_rejected(2, false, true));
    assert!(order::download_failed(6, true, false));
    assert!(!order::download_failed(6, true, true));
}

#[test]
fn missing_recipe_and_empty_job_are_distinct_from_other_failures_and_local_runs() {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    assert_eq!(
        order::clear_recipe(Err(NotFound), |e| *e == NotFound),
        Ok(())
    );
    assert_eq!(
        order::clear_recipe(Err(PermissionDenied), |e| *e == NotFound),
        Err(PermissionDenied)
    );
    assert_eq!(order::environment(Some(""), |name| name, || "local"), "");
    assert_eq!(
        order::environment(None, |_: &str| "hosted", || "local"),
        "local"
    );
    assert!(order::staged_recipe(true, false, true));
    assert!(order::staged_recipe(true, true, false));
    assert!(!order::staged_recipe(false, true, false));
    assert!(!order::staged_recipe(true, false, false));
    assert_eq!(order::batch_index(false), 0);
    assert_eq!(order::batch_index(true), 1);
}

#[test]
fn finite_checks_return_the_first_failure_without_later_calls() {
    use std::cell::Cell;
    for failure in 0..=5 {
        let next = Cell::new(0);
        let result = order::each(5, |index| {
            assert_eq!(index, next.replace(index + 1));
            if index == failure { Err(index) } else { Ok(()) }
        });
        assert_eq!(next.get(), (failure + 1).min(5));
        assert_eq!(result.err(), (failure < 5).then_some(failure));
    }
}

#[test]
fn scope_passes_the_hosted_inode_and_stops_on_the_first_error() {
    use std::cell::Cell;
    for failure in 0..=6 {
        let next = Cell::new(0);
        let step = |n| {
            assert_eq!(n, next.replace(n + 1));
            if n == failure { Err(n) } else { Ok(()) }
        };
        let outcome = order::scope_checks(
            || step(0),
            || step(1),
            || step(2).map(|_| 503),
            |inode| {
                assert_eq!(inode, 503);
                step(3)
            },
            || step(4),
            || step(5),
        );
        assert_eq!(next.get(), (failure + 1).min(6));
        assert_eq!(outcome.err(), (failure < 6).then_some(failure));
    }
}

#[test]
fn directory_scan_keeps_the_first_error_or_positive_observation() {
    for (items, expected) in [
        ([Ok(false), Err("read"), Ok(true)], Err("read")),
        ([Ok(false), Ok(true), Err("late")], Ok(true)),
        ([Ok(false); 3], Ok(false)),
    ] {
        let actual = items.into_iter().try_for_each(order::directory_step);
        assert_eq!(order::directory_result(actual), expected);
    }
}
