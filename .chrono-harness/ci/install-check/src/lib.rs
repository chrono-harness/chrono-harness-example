//! The Python entry supplies unittest discovery, assertions, and the host policy module.
mod order;
mod scope;

#[cfg(test)]
#[path = "../tests/python.rs"]
mod python_tests;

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

// verus-boundary 9b63c227f43d09d1c95f0e1dc81407c3d7c0f99c07b9c5f952e07215e0d72f3e Construct the Python assertion error on the rejection path selected by order::check.
fn check(accepted: bool, message: impl Into<String>) -> PyResult<()> {
    order::check(accepted, || PyAssertionError::new_err(message.into()))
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
    // verus-boundary fc50e9a8ff891233778eb5e6a6729440fcc03e703e33d869314ee4ccbd8a8441 Create temporary Unix directories and command symlinks via order::observe and order::each.
    fn new(installer: PathBuf, entry: &Path, commands: &[&str]) -> PyResult<Self> {
        let directory = fs::canonicalize(entry)?.parent().unwrap().to_owned();
        let platform = order::observe(cfg!(target_os = "macos"), || "darwin", || "linux");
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
        order::each(commands.len(), |i| symlink(&mock, bin.join(commands[i])))?;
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

    // verus-boundary 1e1641e8fcc0b700027691859ebb60d19e779d18f6db7d6a743863636823b237 Encode a fixture environment entry as native OsString values.
    fn set(&mut self, key: &str, value: &OsStr) {
        self.environment.insert(key.into(), value.to_owned());
    }

    // verus-boundary 679851190ea4ab3146310fec8f599a6a56ff2e966df8b86d9dd0c17f4faefa2a Pass isolated argv, environment and cwd to Command::output and return its original process result.
    fn install(&self, arguments: &[&str], variables: &[(&str, &OsStr)]) -> PyResult<Output> {
        let mut command = Command::new("/bin/sh");
        command
            .arg(&self.installer)
            .args(arguments)
            .current_dir(&self.checkout)
            .env_clear()
            .envs(&self.environment)
            .envs(variables.iter().copied());
        #[cfg(not(test))]
        let result = command.output();
        #[cfg(test)]
        let result = python_tests::output(&command);
        Ok(result?)
    }

    // verus-boundary 526ba2d96dcce6903c770f20461cad4208c76026ff2e8a6fe056a2cd969f64d7 Feed read_dir byte-prefix observations and I/O errors to directory_step and directory_result.
    fn staged(&self) -> PyResult<bool> {
        let scan = fs::read_dir(&self.root)?.try_for_each(|entry| {
            order::directory_step(entry.map(|file| {
                file.file_name()
                    .as_encoded_bytes()
                    .starts_with(b"example-mise.")
            }))
        });
        Ok(order::directory_result(scan)?)
    }
}

// verus-boundary 4365bc83b5f3fea5fc6969dfde44be1fd18fe92d210094bd4dae0d02638446e2 Read the Unix exit code and signal for order::termination.
fn status(out: &Output) -> i64 {
    order::termination(out.status.code(), out.status.signal())
        .expect("missing process termination status")
}

// verus-boundary 6d675493b525e046e1b34f0184af48a5c87fedf1166de1eb23e60475e348f76e Format the mismatch from require_status with captured stderr as a Python assertion.
fn status_is(out: &Output, expected: i64) -> PyResult<()> {
    order::require_status(status(out), expected, |observed, wanted| {
        PyAssertionError::new_err(format!(
            "{observed} != {wanted}: {:?}",
            String::from_utf8_lossy(&out.stderr)
        ))
    })
}

// verus-boundary 84efca39fdd00b0cd383b4be2757be1686855a249bbf3ae9aaca8f99ca808822 Read the lossy UTF-8 stderr substring observation for check.
fn diagnostic(out: &Output, message: &str) -> PyResult<()> {
    check(
        String::from_utf8_lossy(&out.stderr).contains(message),
        format!(
            "missing {message:?} in {:?}",
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

// verus-boundary 74bbbce4ee1854815e5a442390231efba787a62522cc3a332a513daf1c857a3b Bind Python enter, exit, traceback and truth queries to order::subtest.
fn subtest(context: Bound<'_, PyAny>, body: impl FnOnce() -> PyResult<()>) -> PyResult<()> {
    let py = context.py();
    order::subtest(
        context.call_method0("__enter__").map(|_| ()),
        body,
        || {
            context
                .call_method1("__exit__", (py.None(), py.None(), py.None()))
                .map(|_| ())
        },
        |error| {
            context
                .call_method1(
                    "__exit__",
                    (error.get_type(py), error.value(py), error.traceback(py)),
                )?
                .is_truthy()
        },
    )
}

#[pyfunction]
// verus-boundary afb393061db9760eaa2de7e5cce0a9e88a7b07b0dd568b884045fab1024d1c74 Bind unittest variables, installer output and link observations to each, storage_rejected and external_storage.
fn storage(case: &Bound<'_, PyAny>, installer: PathBuf, entry: PathBuf) -> PyResult<()> {
    let f = Fixture::new(installer, &entry, &["dirname", "mise", "ln"])?;
    let outside = f.root.join("external tools");
    fs::create_dir(&outside)?;
    let alias = f.root.join("points-inside");
    symlink(&f.checkout, &alias)?;
    let inner = f.checkout.join("tools");
    let rejected = alias.join("tools");
    let keys = [
        "CHRONO_EXAMPLE_INSTALL_ROOT",
        "MISE_DATA_DIR",
        "XDG_DATA_HOME",
        "MISE_INSTALLS_DIR",
        "MISE_INSTALL_STORE_DIR",
        "MISE_DOWNLOADS_DIR",
    ];
    order::each(keys.len(), |i| {
        let key = keys[i];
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
        })
    })?;
    let out = f.install(
        &[],
        &[
            ("MISE_DATA_DIR", inner.as_os_str()),
            ("CHRONO_EXAMPLE_INSTALL_ROOT", outside.as_os_str()),
        ],
    )?;
    order::external_storage(
        |expected| status_is(&out, expected),
        || {
            check(
                fs::read(&f.log)? == outside.as_os_str().as_encoded_bytes(),
                "unexpected mise data directory",
            )
        },
        || {
            check(
                fs::read_link(f.checkout.join(".chrono-harness/bin/chrono-worktree"))?
                    == outside.join("chrono-worktree"),
                "wrong worktree link",
            )
        },
        || check(!inner.exists(), "created the internal storage directory"),
    )
}

#[pyfunction]
// verus-boundary dc967b535028f70fb845c9fb6be99d5b374bc4ad57dfc89a773c7f99e2c162df Supply platform fixtures, stderr and filesystem observations to no_download, each and download_failed.
fn missing_manager(installer: PathBuf, entry: PathBuf) -> PyResult<()> {
    let mut f = Fixture::new(installer, &entry, &["dirname", "uname", "curl"])?;
    f.set("RUNNER_TEMP", f.root.clone().as_os_str());
    let run = |variables: &[(&str, &OsStr)]| {
        fs::write(&f.log, [])?;
        f.install(&[], variables)
    };
    let local = run(&[])?;
    order::no_download(
        |expected| status_is(&local, expected),
        || diagnostic(&local, "Install mise"),
        || {
            check(
                fs::read(&f.log)?.is_empty(),
                "attempted a download outside Actions",
            )
        },
    )?;
    let platforms = [
        ("Darwin", "arm64", "macos-arm64"),
        ("Linux", "x86_64", "linux-x64"),
    ];
    order::each(platforms.len(), |i| {
        let (os, arch, asset) = platforms[i];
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
        )
    })?;
    let unsupported = run(&[
        ("GITHUB_ACTIONS", "true".as_ref()),
        ("TEST_OS", "Linux".as_ref()),
        ("TEST_ARCH", "arm64".as_ref()),
    ])?;
    order::no_download(
        |expected| status_is(&unsupported, expected),
        || diagnostic(&unsupported, "Unsupported runner platform"),
        || {
            check(
                fs::read(&f.log)?.is_empty(),
                "attempted a download for unsupported platform",
            )
        },
    )
}

#[pyfunction]
// verus-boundary 2d2ed78fe5429f31df737108f687c44c6e7817e98a68b8402f8945177ab22f96 Decode the Python projection and bind require and assertRaisesRegex to each, subtest and observe.
fn adoption(
    case: &Bound<'_, PyAny>,
    projection: &Bound<'_, PyAny>,
    require: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = case.py();
    let examples = py
        .import("json")?
        .call_method1("loads", (projection.call1(("adoption_examples",))?,))?;
    let rows = examples.cast::<PyList>()?;
    order::each(rows.len(), |i| {
        let row = rows.get_item(i)?;
        let rule = row.get_item(0)?;
        let value = row.get_item(1)?;
        let expected = row.get_item(2)?.is_truthy()?;
        let params = PyDict::new(py);
        params.set_item("rule", &rule)?;
        params.set_item("value", &value)?;
        subtest(case.call_method("subTest", (), Some(&params))?, || {
            let args = ("adoption", &rule, &value, &rule);
            order::observe(
                expected,
                || require.call1(args),
                || {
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
                    )
                },
            )?;
            Ok(())
        })
    })
}

#[pymodule]
// verus-boundary 7de57bf468647f9999c8190c35adb75f869bea13cf1d96547e6bf8ffe2d70c60 Register the four PyO3 functions on the Python module.
fn install_check(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(storage, module)?)?;
    module.add_function(wrap_pyfunction!(missing_manager, module)?)?;
    module.add_function(wrap_pyfunction!(scope::rust_scope, module)?)?;
    module.add_function(wrap_pyfunction!(adoption, module)?)?;
    Ok(())
}
