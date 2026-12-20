use super::*;

#[test]
fn installation_returns_the_first_stage_error_without_advancing() {
    struct Steps {
        stop: usize,
        calls: Vec<&'static str>,
    }
    impl Steps {
        fn record(&mut self, name: &'static str) -> Result<(), String> {
            self.calls.push(name);
            if self.calls.len() == self.stop {
                Err(name.to_owned())
            } else {
                Ok(())
            }
        }
    }
    impl driver::Installation for Steps {
        type Error = String;
        fn fixed(&mut self) -> Result<(), String> {
            self.record("fixed")
        }
        fn rejected(&mut self) -> Result<(), String> {
            self.record("rejected")
        }
        fn exact(&mut self) -> Result<(), String> {
            self.record("exact")
        }
        fn trace(&mut self) -> Result<(), String> {
            self.record("trace")
        }
        fn stable(&mut self) -> Result<(), String> {
            self.record("stable")
        }
        fn version(&mut self) -> Result<(), String> {
            self.record("version")
        }
    }
    let expected = ["fixed", "rejected", "exact", "trace", "stable", "version"];
    for stop in 1..=expected.len() + 1 {
        let mut host = Steps {
            stop,
            calls: vec![],
        };
        let result = driver::verify_installation(&mut host);
        assert_eq!(result.err().as_deref(), expected.get(stop - 1).copied());
        assert_eq!(host.calls, expected[..stop.min(expected.len())]);
    }
}

#[test]
fn tag_cardinality_and_diagnostic_rejection() {
    for n in 0..=3 {
        assert_eq!(
            policy::tag_pair(n, |m| m, || 3),
            if n == 2 { Ok(()) } else { Err(n) }
        );
    }
    for status in [0, 1, -9] {
        for mismatch in [true, false] {
            let result = policy::reject_checksum(status, || Ok(mismatch), || Ok("rejected"));
            assert_eq!(result.is_ok(), status != 0 && mismatch);
        }
    }
}

#[test]
fn pin_normalization_requires_a_single_distinct_pin() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let pattern = py
            .import("re")?
            .call_method1("compile", (PyBytes::new(py, b"(ref@)([a-f]+)"),))?;
        let input = |s: &[u8]| PyBytes::new(py, s);
        let module = PyModule::new(py, "template_verifier")?;
        template_verifier(&module)?;
        for bad in [b"none".as_slice(), b"ref@a ref@b"] {
            assert!(
                module
                    .call_method1("normalize", (&pattern, input(bad)))
                    .unwrap_err()
                    .is_instance_of::<PyValueError>(py)
            );
        }
        let normalized = module.call_method1("normalize", (&pattern, input(b"ref@ab ref@ab")))?;
        assert_eq!(normalized.extract::<Vec<u8>>()?, b"ref@PIN ref@PIN");
        Ok(())
    })
    .unwrap();
}

#[pyclass]
struct RenderInput {
    tokens: &'static str,
    cwd: PathBuf,
}
#[pymethods]
impl RenderInput {
    fn cwd<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py.import("pathlib")?.call_method1("Path", (&self.cwd,))
    }
    fn safe_load<'py>(&self, py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyDict>> {
        assert_eq!(text, "answers");
        let result = PyDict::new(py);
        result.set_item("_src_path", "gh:owner/repo")?;
        result.set_item("_commit", "v1.2.3")?;
        Ok(result)
    }
    #[pyo3(signature=(args, *, text))]
    fn check_output(&self, args: Vec<String>, text: bool) -> &'static str {
        assert!(text);
        assert_eq!(
            args,
            [
                "git",
                "ls-remote",
                "--exit-code",
                "https://github.com/owner/repo.git",
                "refs/tags/v1.2.3"
            ]
        );
        self.tokens
    }
}
#[test]
fn malformed_tag_responses_stop_before_copying() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let globals = PyDict::new(py);
        globals.set_item("require_adoption", wrap_pyfunction!(require_adoption, py)?)?;
        let temp = py
            .import("tempfile")?
            .getattr("TemporaryDirectory")?
            .call0()?;
        let cwd = temp.getattr("name")?.extract::<PathBuf>()?;
        fs::create_dir(cwd.join(".chrono-harness"))?;
        fs::write(cwd.join(".chrono-harness/template-answers.yml"), "answers")?;
        for (tokens, expected) in [
            ("abc", "not enough values to unpack (expected 2, got 1)"),
            ("abc ref extra", "too many values to unpack (expected 2)"),
        ] {
            let fixture = Bound::new(
                py,
                RenderInput {
                    tokens,
                    cwd: cwd.clone(),
                },
            )?;
            for name in ["Path", "yaml", "subprocess"] {
                globals.set_item(name, &fixture)?;
            }
            let err = verify(fixture.as_any(), &globals).unwrap_err();
            assert!(err.is_instance_of::<PyValueError>(py));
            assert_eq!(err.value(py).to_string(), expected);
        }
        temp.call_method0("cleanup").map(|_| ())
    })
    .unwrap();
}

#[test]
fn render_stops_at_the_first_failed_file() {
    use std::cell::Cell;
    for failure in 0..=4 {
        let next = Cell::new(0);
        let outcome = policy::verify_render(
            || {
                policy::each(&[0, 1, 2], |i| {
                    assert_eq!(next.replace(i + 1), i);
                    if failure == i { Err(i) } else { Ok(()) }
                })
            },
            || {
                assert_eq!(next.replace(4), 3);
                if failure == 3 { Err(3) } else { Ok(()) }
            },
        );
        assert_eq!(outcome.err(), (failure < 4).then_some(failure));
        assert_eq!(next.get(), (failure + 1).min(4));
    }
}

use std::fs;
use std::path::{Path, PathBuf};

const RECEIPT: &str = ".chrono-harness/state/tool-selection/versions.toml";
const EXACT: &str = "chrono-diagnostics = [\"1.2.3\"]\n";
const STABLE: &str = "chrono-diagnostics = [\"1.2.4\"]\n";

const RECIPE: &str = r#"
[tools.other]
[tools."http:chrono-diagnostics"]
version = "1.2.3"
[tools."http:chrono-diagnostics".platforms]
linux = { checksum = "sha256:aaa" }
mac = { checksum = "sha256:bbb" }
"#;

#[pyfunction]
fn copyfile(source: &str, target: PathBuf) -> PyResult<()> {
    assert_eq!(source, MANIFEST);
    fs::write(target, RECIPE)?;
    Ok(())
}

#[pyfunction]
fn loads<'py>(py: Python<'py>, input: &str) -> PyResult<Bound<'py, PyDict>> {
    let data = PyDict::new(py);
    match input {
        EXACT => data.set_item("chrono-diagnostics", vec!["1.2.3"])?,
        STABLE => data.set_item("chrono-diagnostics", vec!["1.2.4"])?,
        RECIPE => {
            let tools = PyDict::new(py);
            let diagnostics = PyDict::new(py);
            let platforms = PyDict::new(py);
            for (os, digest) in [("linux", "sha256:aaa"), ("mac", "sha256:bbb")] {
                let item = PyDict::new(py);
                item.set_item("checksum", digest)?;
                platforms.set_item(os, item)?;
            }
            diagnostics.set_item("version", "1.2.3")?;
            diagnostics.set_item("platforms", platforms)?;
            tools.set_item("other", PyDict::new(py))?;
            tools.set_item("http:chrono-diagnostics", diagnostics)?;
            data.set_item("tools", tools)?;
        }
        _ => panic!("unexpected receipt or recipe"),
    }
    Ok(data)
}

#[pyfunction]
#[pyo3(signature=(rule, value, error, expected=None))]
fn require_adoption(
    rule: &str,
    value: &Bound<'_, PyAny>,
    error: &str,
    expected: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let accepted = match rule {
        "source" => value.extract::<String>()? == "gh:owner/repo",
        "tag" => value.extract::<String>()? == "v1.2.3",
        "exact-names" | "stable-names" => value.extract::<Vec<String>>()? == ["chrono-diagnostics"],
        "trace" => value.extract::<Vec<String>>()? == ["ready", "flush", "done"],
        "stable-version" => value.extract::<String>()? == "1.2.4",
        "exact-version" | "file" | "checked-version" => value.eq(expected.unwrap())?,
        _ => panic!("unexpected rule {rule}"),
    };
    if !accepted {
        return Err(PyValueError::new_err(error.to_owned()));
    }
    Ok(())
}

#[pyclass]
struct Commands {
    step: usize,
    mode: &'static str,
}

#[pymethods]
impl Commands {
    #[pyo3(signature=(args, **options))]
    fn run<'py>(
        &mut self,
        py: Python<'py>,
        args: Vec<String>,
        options: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let opts = options.unwrap();
        let env = opts
            .get_item("env")?
            .unwrap()
            .extract::<std::collections::BTreeMap<String, String>>()?;
        let cwd = opts.get_item("cwd")?.unwrap().extract::<PathBuf>()?;
        let receipt = cwd.join(RECEIPT);
        let fixed = env.get("CHRONO_CI_FIXED_PINS").map(Path::new);
        let channel = env.get("CHRONO_TOOL_CHANNEL").map(String::as_str);
        assert_eq!(env["MISE_DISABLE_TOOLS"], "other");
        assert_eq!(Path::new(&env["MISE_TRUSTED_CONFIG_PATHS"]), cwd);
        let result = py.import("types")?.getattr("SimpleNamespace")?.call0()?;
        let stage = self.step;
        self.step += 1;
        let capture = matches!(stage, 1 | 3 | 5);
        for (name, enabled) in [
            ("capture_output", capture),
            ("text", capture),
            ("check", stage != 1),
        ] {
            assert_eq!(
                opts.get_item(name)?.map(|v| v.is_truthy().unwrap()),
                enabled.then_some(true)
            );
        }
        if stage != 3 {
            assert!(!opts.contains("input")?);
        }
        if matches!(stage, 0 | 1 | 2 | 4) {
            assert_eq!(args, ["sh", ".chrono-harness/install-tools.sh"]);
        }
        if stage >= 3 {
            assert_eq!((fixed, channel), (None, None));
        }
        match stage {
            0 => {
                assert_eq!(fixed, Some(cwd.join(MANIFEST).as_path()));
                assert_eq!(channel, None);
                fs::write(receipt, EXACT)?;
            }
            1 => {
                assert_eq!(fixed, Some(cwd.join("invalid-checksums.toml").as_path()));
                assert_eq!(channel, None);
                let bad = fs::read_to_string(fixed.unwrap())?;
                assert_eq!(
                    bad.matches(&format!("sha256:{}", "0".repeat(64))).count(),
                    2
                );
                if self.mode == "overwrite" {
                    fs::write(receipt, STABLE)?;
                }
                result.setattr("returncode", if self.mode == "accepted" { 0 } else { 2 })?;
                result.setattr(
                    "stderr",
                    if self.mode == "unrelated" {
                        "network"
                    } else {
                        "SHA-256 mismatch for test"
                    },
                )?;
            }
            2 => {
                assert_eq!(channel, Some("v1.2.3"));
                assert_eq!(fixed, Some(cwd.join("invalid-checksums.toml").as_path()));
                fs::write(receipt, EXACT)?;
            }
            3 => {
                assert_eq!(
                    args,
                    [
                        "mise",
                        "exec",
                        "--",
                        "chrono-diagnostics",
                        "trace-events-v1",
                        "--sink-only",
                        "example"
                    ]
                );
                assert_eq!(
                    opts.get_item("input")?.unwrap().extract::<String>()?,
                    "\"finish\"\n\"ok\"\n"
                );
                if self.mode == "trace" {
                    return Err(PyValueError::new_err("trace failed"));
                }
                result.setattr("stdout", "ready\nflush\ndone\n")?;
            }
            4 => fs::write(receipt, STABLE)?,
            5 => {
                assert_eq!(
                    args,
                    ["mise", "exec", "--", "chrono-diagnostics", "--version"]
                );
                result.setattr("stdout", "chrono-diagnostics 1.2.4\n")?;
            }
            _ => panic!("unexpected command"),
        }
        Ok(result)
    }
}

#[test]
fn fixed_rejected_exact_trace_stable_version() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let globals = PyDict::new(py);
        let shutil = PyModule::new(py, "shutil")?;
        shutil.add_function(wrap_pyfunction!(copyfile, &shutil)?)?;
        globals.set_item("shutil", shutil)?;
        globals.set_item("require_adoption", wrap_pyfunction!(require_adoption, py)?)?;
        let tomllib = PyModule::new(py, "tomllib")?;
        tomllib.add_function(wrap_pyfunction!(loads, &tomllib)?)?;
        globals.set_item("tomllib", tomllib)?;
        let os = PyModule::new(py, "os")?;
        let env = PyDict::new(py);
        env.set_item("CHRONO_TOOL_CHANNEL", "inherited")?;
        os.add("environ", env)?;
        globals.set_item("os", os)?;
        for (mode, count, expected) in [
            (
                "accepted",
                2,
                Some("expected a diagnostics checksum mismatch"),
            ),
            (
                "unrelated",
                2,
                Some("expected a diagnostics checksum mismatch"),
            ),
            (
                "overwrite",
                2,
                Some("a rejected recipe changed the tool selection"),
            ),
            ("trace", 4, Some("trace failed")),
            ("ok", 6, None),
        ] {
            let temporary = py
                .import("tempfile")?
                .getattr("TemporaryDirectory")?
                .call0()?;
            let path = temporary.getattr("name")?.extract::<PathBuf>()?;
            for f in [MANIFEST, RECEIPT] {
                fs::create_dir_all(path.join(f).parent().unwrap())?;
            }
            let root = py.import("pathlib")?.call_method1("Path", (path,))?;
            let cmd = Bound::new(py, Commands { step: 0, mode })?;
            globals.set_item("subprocess", &cmd)?;
            let result = install_diagnostics(&root, &globals);
            assert_eq!(cmd.borrow().step, count, "{mode}: {result:?}");
            match expected {
                Some(message) => assert!(
                    result
                        .unwrap_err()
                        .value(py)
                        .to_string()
                        .starts_with(message)
                ),
                None => result?,
            }
            temporary.call_method0("cleanup")?;
        }
        Ok(())
    })
    .unwrap();
}
