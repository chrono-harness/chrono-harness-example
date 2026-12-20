//! Run the shipped Python launcher against the installed extension in an isolated interpreter.
#![cfg(feature = "embedded")]

use pyo3::exceptions::{PySystemExit, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::path::{Path, PathBuf};

#[pyclass]
struct Output {
    mode: &'static str,
    stream: Py<PyAny>,
    original: Py<PyAny>,
    exits: usize,
}

#[pymethods]
impl Output {
    #[pyo3(signature = (file, mode, *, encoding))]
    fn __call__<'py>(
        this: Bound<'py, Self>,
        file: &str,
        mode: &str,
        encoding: &str,
    ) -> Bound<'py, Self> {
        assert_eq!((file, mode, encoding), ("output", "a", "utf-8"));
        this
    }

    fn __enter__(&self, py: Python<'_>) -> PyResult<()> {
        self.stream.bind(py).call_method0("__enter__")?;
        if self.mode == "prepare" {
            py.import("builtins")?.delattr("print")?;
        }
        Ok(())
    }

    fn write(&self, py: Python<'_>, text: &str) -> PyResult<()> {
        if matches!(self.mode, "write" | "both") {
            return Err(PyValueError::new_err("write failed"));
        }
        self.stream.bind(py).call_method1("write", (text,))?;
        Ok(())
    }

    fn __exit__(
        &mut self,
        py: Python<'_>,
        kind: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
        trace: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.exits += 1;
        self.original = value.clone().unbind();
        self.stream
            .bind(py)
            .call_method1("__exit__", (kind, value, trace))?;
        if matches!(self.mode, "close" | "both") {
            return Err(PyValueError::new_err("close failed"));
        }
        Ok(())
    }
}

#[test]
fn actual_archive_entry_closes_once_and_reports_the_original_error() {
    let ci = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let previous = std::env::current_dir().unwrap();
    std::env::set_current_dir(tmp.path()).unwrap();
    Python::initialize();
    let result = Python::attach(|py| -> PyResult<()> {
        let entry = ci.join("archive-context.py");
        let sys = py.import("sys")?;
        let platform = sys.getattr("platform")?.extract::<String>()?;
        let library = ci
            .parent()
            .unwrap()
            .join("state/native")
            .join(&platform)
            .join("archive/archive_context_host.abi3.so");
        let run = py.import("runpy")?.getattr("run_path")?;
        let io = py.import("io")?.getattr("StringIO")?;
        let builtins = py.import("builtins")?;
        let original_open = builtins.getattr("open")?;
        let print = builtins.getattr("print")?;
        let env = PyDict::new(py);
        let context = serde_json::json!({"schema_version":2,"operation":"validate.delta","base":"a".repeat(40),"candidate":"f".repeat(64),"dev_tip":"a".repeat(40)}).to_string();
        env.set_item("FULL_CONTEXT", &context)?;
        env.set_item("GITHUB_OUTPUT", "output")?;
        py.import("os")?.setattr("environ", env)?;
        let uninstalled = tmp.path().join("ci/archive-context.py");
        std::fs::create_dir("ci")?;
        std::fs::copy(&entry, &uninstalled)?;
        for empty_group in [false, true] {
            if empty_group {
                std::fs::create_dir_all(Path::new("state/native").join(&platform).join("archive"))?;
            }
            let error = run.call1((uninstalled.to_str().unwrap(),)).unwrap_err();
            assert!(error.is_instance_of::<PySystemExit>(py), "{error}");
            assert_eq!(
                error.value(py).getattr("code")?.extract::<String>()?,
                "Missing archive extension. Run sh .chrono-harness/ci/native.sh archive"
            );
            assert!(!Path::new("context.json").exists());
            assert!(!Path::new("output").exists());
        }
        py.import("traceback")?;
        for mode in ["success", "prepare", "write", "close", "both"] {
            let sink = Bound::new(
                py,
                Output {
                    mode,
                    stream: io.call0()?.unbind(),
                    original: py.None(),
                    exits: 0,
                },
            )?;
            let stderr = io.call0()?;
            let previous_stderr = sys.getattr("stderr")?;
            sys.setattr("stderr", &stderr)?;
            builtins.setattr("open", &sink)?;
            let outcome = run.call1((entry.to_str().unwrap(),));
            builtins.setattr("print", &print)?;
            builtins.setattr("open", &original_open)?;
            sys.setattr("stderr", previous_stderr)?;
            let error = outcome.unwrap_err();
            let module = py
                .import("archive_context_host")?
                .getattr("__file__")?
                .extract::<PathBuf>()?;
            assert_eq!(module.canonicalize()?, library.canonicalize()?);
            let observed = sink.borrow();
            assert_eq!(observed.exits, 1, "{mode}: {error}");
            assert!(observed.stream.bind(py).getattr("closed")?.is_truthy()?);
            assert_eq!(std::fs::read_to_string("context.json")?, context);
            assert!(error.is_instance_of::<PySystemExit>(py), "{mode}: {error}");
            assert_eq!(
                error.value(py).getattr("code")?.extract::<u8>()?,
                u8::from(mode != "success")
            );
            let diagnostic = stderr.call_method0("getvalue")?.extract::<String>()?;
            let original = observed.original.bind(py);
            match mode {
                "success" => assert!(diagnostic.is_empty() && original.is_none()),
                "prepare" => assert!(
                    diagnostic.contains("AttributeError") && original.to_string().contains("print"),
                    "{diagnostic}"
                ),
                "write" => assert!(
                    diagnostic.contains("write failed") && original.to_string() == "write failed"
                ),
                "close" => assert!(diagnostic.contains("close failed") && original.is_none()),
                "both" => assert!(
                    diagnostic.contains("write failed")
                        && diagnostic.contains("close failed")
                        && original.to_string() == "write failed",
                    "{diagnostic}"
                ),
                _ => unreachable!(),
            }
        }
        Ok(())
    });
    std::env::set_current_dir(previous).unwrap();
    result.unwrap();
}
