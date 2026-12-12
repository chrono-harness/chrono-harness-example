//! The Python entry supplies unittest discovery, assertions, and the host policy module.
mod order;
mod scope;

use pyo3::exceptions::{PyAssertionError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

fn check(accepted: bool, message: impl Into<String>) -> PyResult<()> {
    if accepted {
        Ok(())
    } else {
        Err(PyAssertionError::new_err(message.into()))
    }
}

struct Fixture {
    _temporary: TempDir,
    root: PathBuf,
    checkout: PathBuf,
    installer: PathBuf,
    log: PathBuf,
    environment: BTreeMap<OsString, OsString>,
}

impl Fixture {
    fn new(installer: PathBuf, entry: &Path, commands: &[&str]) -> PyResult<Self> {
        let directory = fs::canonicalize(entry)?.parent().unwrap().to_owned();
        let platform = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        };
        let mock = directory
            .join("install-check")
            .join(platform)
            .join("installer-test-command");
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().to_owned();
        let checkout = root.join("checkout");
        let bin = root.join("commands");
        let log = root.join("calls");
        fs::create_dir(&checkout)?;
        fs::create_dir(&bin)?;
        for name in commands {
            symlink(&mock, bin.join(name))?;
        }
        let environment = [("PATH", &bin), ("HOME", &root), ("INSTALL_CALLS", &log)]
            .map(|(key, path)| (key.into(), path.as_os_str().to_owned()))
            .into();
        Ok(Self {
            _temporary: temporary,
            root,
            checkout,
            installer,
            log,
            environment,
        })
    }

    fn set(&mut self, key: &str, value: &OsStr) {
        self.environment.insert(key.into(), value.to_owned());
    }

    fn install(&self, arguments: &[&str], variables: &[(&str, &OsStr)]) -> PyResult<Output> {
        Ok(Command::new("/bin/sh")
            .arg(&self.installer)
            .args(arguments)
            .current_dir(&self.checkout)
            .env_clear()
            .envs(&self.environment)
            .envs(variables.iter().copied())
            .output()?)
    }

    fn staged(&self) -> PyResult<bool> {
        for item in fs::read_dir(&self.root)? {
            if item?
                .file_name()
                .as_encoded_bytes()
                .starts_with(b"example-mise.")
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn status(out: &Output) -> i32 {
    out.status
        .code()
        .unwrap_or_else(|| -out.status.signal().unwrap())
}

fn status_is(out: &Output, expected: i32) -> PyResult<()> {
    check(
        status(out) == expected,
        format!(
            "{} != {expected}: {:?}",
            status(out),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn diagnostic(out: &Output, message: &str) -> PyResult<()> {
    check(
        String::from_utf8_lossy(&out.stderr).contains(message),
        format!(
            "missing {message:?} in {:?}",
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn subtest(context: Bound<'_, PyAny>, body: impl FnOnce() -> PyResult<()>) -> PyResult<()> {
    let py = context.py();
    context.call_method0("__enter__")?;
    match body() {
        Ok(()) => {
            context.call_method1("__exit__", (py.None(), py.None(), py.None()))?;
            Ok(())
        }
        Err(error) => {
            let suppressed = context.call_method1(
                "__exit__",
                (error.get_type(py), error.value(py), error.traceback(py)),
            )?;
            if suppressed.is_truthy()? {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

#[pyfunction]
fn storage(case: &Bound<'_, PyAny>, installer: PathBuf, entry: PathBuf) -> PyResult<()> {
    let f = Fixture::new(installer, &entry, &["dirname", "mise", "ln"])?;
    let outside = f.root.join("external tools");
    fs::create_dir(&outside)?;
    let alias = f.root.join("points-inside");
    symlink(&f.checkout, &alias)?;
    let inner = f.checkout.join("tools");
    let rejected = alias.join("tools");
    for key in [
        "CHRONO_EXAMPLE_INSTALL_ROOT",
        "MISE_DATA_DIR",
        "XDG_DATA_HOME",
        "MISE_INSTALLS_DIR",
        "MISE_INSTALL_STORE_DIR",
        "MISE_DOWNLOADS_DIR",
    ] {
        let variables = PyDict::new(case.py());
        variables.set_item("variable", key)?;
        subtest(case.call_method("subTest", (), Some(&variables))?, || {
            let out = f.install(&[], &[(key, rejected.as_os_str())])?;
            check(
                order::storage_rejected(status(&out), inner.exists(), f.log.exists()),
                format!(
                    "{key}: {:?}, {:?}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                ),
            )
        })?;
    }
    let out = f.install(
        &[],
        &[
            ("MISE_DATA_DIR", inner.as_os_str()),
            ("CHRONO_EXAMPLE_INSTALL_ROOT", outside.as_os_str()),
        ],
    )?;
    status_is(&out, 0)?;
    check(
        fs::read(&f.log)? == outside.as_os_str().as_encoded_bytes(),
        "unexpected mise data directory",
    )?;
    check(
        fs::read_link(f.checkout.join(".chrono-harness/bin/chrono-worktree"))?
            == outside.join("chrono-worktree"),
        "wrong worktree link",
    )?;
    check(!inner.exists(), "created the internal storage directory")
}

#[pyfunction]
fn missing_manager(installer: PathBuf, entry: PathBuf) -> PyResult<()> {
    let mut f = Fixture::new(installer, &entry, &["dirname", "uname", "curl"])?;
    f.set("RUNNER_TEMP", f.root.clone().as_os_str());
    let run = |variables: &[(&str, &OsStr)]| {
        fs::write(&f.log, [])?;
        f.install(&[], variables)
    };
    let local = run(&[])?;
    status_is(&local, 1)?;
    diagnostic(&local, "Install mise")?;
    check(
        fs::read(&f.log)?.is_empty(),
        "attempted a download outside Actions",
    )?;
    for (os, arch, asset) in [
        ("Darwin", "arm64", "macos-arm64"),
        ("Linux", "x86_64", "linux-x64"),
    ] {
        let out = run(&[
            ("GITHUB_ACTIONS", "true".as_ref()),
            ("TEST_OS", os.as_ref()),
            ("TEST_ARCH", arch.as_ref()),
        ])?;
        let log = fs::read_to_string(&f.log)?;
        check(
            order::download_failed(
                status(&out),
                log.trim().ends_with(&format!("/mise-v2026.11.12-{asset}")),
                f.staged()?,
            ),
            format!(
                "unexpected download for {os}/{arch}: {log:?}, {:?}",
                out.status
            ),
        )?;
    }
    let unsupported = run(&[
        ("GITHUB_ACTIONS", "true".as_ref()),
        ("TEST_OS", "Linux".as_ref()),
        ("TEST_ARCH", "arm64".as_ref()),
    ])?;
    status_is(&unsupported, 1)?;
    diagnostic(&unsupported, "Unsupported runner platform")?;
    check(
        fs::read(&f.log)?.is_empty(),
        "attempted a download for unsupported platform",
    )
}

#[pyfunction]
fn adoption(
    case: &Bound<'_, PyAny>,
    projection: &Bound<'_, PyAny>,
    require: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = case.py();
    let examples = py
        .import("json")?
        .call_method1("loads", (projection.call1(("adoption_examples",))?,))?;
    for row in examples.downcast::<PyList>()? {
        let rule = row.get_item(0)?;
        let value = row.get_item(1)?;
        let expected = row.get_item(2)?.is_truthy()?;
        let params = PyDict::new(py);
        params.set_item("rule", &rule)?;
        params.set_item("value", &value)?;
        subtest(case.call_method("subTest", (), Some(&params))?, || {
            let args = ("adoption", &rule, &value, &rule);
            if expected {
                require.call1(args)?;
            } else {
                case.call_method1(
                    "assertRaisesRegex",
                    (
                        py.get_type::<PyValueError>(),
                        &rule,
                        require,
                        "adoption",
                        &rule,
                        &value,
                        &rule,
                    ),
                )?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

#[pymodule]
fn install_check(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(storage, module)?)?;
    module.add_function(wrap_pyfunction!(missing_manager, module)?)?;
    module.add_function(wrap_pyfunction!(scope::rust_scope, module)?)?;
    module.add_function(wrap_pyfunction!(adoption, module)?)?;
    Ok(())
}
