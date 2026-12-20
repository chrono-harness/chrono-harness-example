use super::*;

#[test]
fn archive_returns_the_first_stage_error_without_advancing() {
    struct Steps {
        stop: usize,
        calls: Vec<Stage>,
    }
    impl Archive for Steps {
        type Error = String;

        fn attempt(&mut self, stage: Stage) -> Result<(), String> {
            self.calls.push(stage);
            if self.calls.len() == self.stop {
                Err(format!("failure {}", self.stop))
            } else {
                Ok(())
            }
        }
    }
    use Stage::*;
    let expected = [
        Schema,
        Operation,
        Base,
        Candidate,
        Tip,
        WriteContext,
        PublishName,
        PrintDigest,
    ];
    for stop in 1..=expected.len() + 1 {
        let mut host = Steps {
            stop,
            calls: vec![],
        };
        let result = driver::run_archive(&mut host);
        assert_eq!(
            result.err(),
            (stop <= expected.len()).then(|| format!("failure {stop}"))
        );
        assert!(host.calls == expected[..stop.min(expected.len())]);
    }
}

fn host<'py>(py: Python<'py>) -> PyResult<PythonArchive<'py>> {
    let context = PyDict::new(py);
    context.set_item("schema_version", 2)?;
    context.set_item("operation", "validate.delta")?;
    context.set_item("base", "a".repeat(40))?;
    context.set_item("candidate", "f".repeat(64))?;
    context.set_item("dev_tip", "a".repeat(40))?;
    Ok(PythonArchive {
        py,
        environment: PyDict::new(py).into_any(),
        raw: PyBytes::new(py, b"original"),
        context: context.into_any(),
    })
}

#[test]
fn validates_python_fields_before_attempting_to_write() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        for (key, message) in [
            ("schema_version", "expected full check context schema 2"),
            ("operation", "expected full check context schema 2"),
            ("base", "invalid fixed base"),
            ("candidate", "invalid fixed candidate"),
            ("dev_tip", "the development tip differs from the base"),
        ] {
            let mut archive = host(py)?;
            archive.context.set_item(key, "wrong")?;
            let error = driver::run_archive(&mut archive).unwrap_err();
            assert!(matches!(error.site, Site::Rejected));
            assert_eq!(error.error.value(py).to_string(), message);
            archive.context.del_item(key)?;
            let missing = driver::run_archive(&mut archive).unwrap_err();
            assert!(
                missing
                    .error
                    .is_instance_of::<pyo3::exceptions::PyKeyError>(py)
            );
        }
        let mut archive = host(py)?;
        archive.context.set_item("candidate", false)?;
        let bad = driver::run_archive(&mut archive).unwrap_err();
        assert!(matches!(bad.site, Site::CandidateType));
        assert!(bad.error.is_instance_of::<PyTypeError>(py));
        Ok(())
    })
    .unwrap();
}

#[pyclass]
struct Sink {
    fail_write: bool,
    fail_close: bool,
    exits: usize,
    original: Option<Py<PyAny>>,
}

#[pymethods]
impl Sink {
    fn write(&self, _data: &str) -> PyResult<()> {
        if self.fail_write {
            return Err(PyValueError::new_err("write failed"));
        }
        Ok(())
    }

    fn __exit__(
        &mut self,
        _kind: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
        _trace: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.exits += 1;
        self.original = Some(value.clone().unbind());
        if self.fail_close {
            return Err(PyTypeError::new_err("close failed"));
        }
        Ok(())
    }
}

#[test]
fn close_is_attempted_once_and_keeps_the_original_exception() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let archive = host(py)?;
        let builtins = py.import("builtins")?;
        for fail_write in [false, true] {
            for fail_close in [false, true] {
                let output = Bound::new(
                    py,
                    Sink {
                        fail_write,
                        fail_close,
                        exits: 0,
                        original: None,
                    },
                )?;
                let result = archive.publish_entered(output.as_any(), builtins.as_any());
                let state = output.borrow();
                assert_eq!(state.exits, 1);
                let original = state.original.as_ref().unwrap().bind(py);
                assert_eq!(original.is_none(), !fail_write);
                if fail_close {
                    let failure = result.unwrap_err();
                    assert!(matches!(failure.site, Site::CloseOutput));
                    assert_eq!(failure.error.value(py).to_string(), "close failed");
                    assert!(failure.error.value(py).getattr("__context__")?.is(original));
                } else if fail_write {
                    let failure = result.unwrap_err();
                    assert!(matches!(failure.site, Site::Publish));
                    assert!(failure.error.value(py).is(original));
                    assert_eq!(original.to_string(), "write failed");
                } else {
                    assert!(result.is_ok());
                }
            }
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn closes_entered_output_on_preparation_error() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let archive = host(py)?;
        let output = py.import("io")?.getattr("StringIO")?.call0()?;
        output.call_method0("__enter__")?;
        let missing_print = PyDict::new(py);
        let err = archive
            .publish_entered(&output, missing_print.as_any())
            .unwrap_err();
        assert!(matches!(err.site, Site::Publish));
        assert!(
            output.getattr("closed")?.is_truthy()?,
            "entered output remained open"
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn publishes_candidate_before_base_and_reports_output_failures() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let archive = host(py)?;
        let missing = archive.publish_name().unwrap_err();
        assert!(matches!(missing.site, Site::OutputVariable));
        let dir = tempfile::tempdir().unwrap();
        archive.environment.set_item("GITHUB_OUTPUT", dir.path())?;
        assert!(matches!(
            archive.publish_name().unwrap_err().site,
            Site::OpenOutput
        ));
        let file = dir.path().join("output");
        archive.environment.set_item("GITHUB_OUTPUT", &file)?;
        archive.publish_name().map_err(|f| f.error)?;
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            format!("name=full-round-{}-{}\n", "f".repeat(64), "a".repeat(40))
        );
        Ok(())
    })
    .unwrap();
}
