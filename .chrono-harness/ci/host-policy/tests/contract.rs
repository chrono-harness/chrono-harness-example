use super::*;

#[test]
fn host_values_observe_row_count_and_unicode() {
    Python::initialize();
    Python::attach(|py| {
        for (text, reason) in [
            ("", "not enough values to unpack (expected 2, got 0)"),
            ("0020", "not enough values to unpack (expected 2, got 1)"),
            ("x\ny\nz", "too many values to unpack (expected 2)"),
        ] {
            let err = host_values(py, PyString::new(py, text).as_any()).unwrap_err();
            assert!(err.is_instance_of::<PyValueError>(py));
            assert_eq!(err.value(py).to_string(), reason);
        }
        let input = PyString::new(py, "0020 3000\n[1,2]");
        let values = host_values(py, input.as_any()).unwrap();
        assert_eq!(
            values.extract::<(String, String, Vec<u8>)>().unwrap(),
            ("0020 3000".into(), " \u{3000}".into(), vec![1, 2])
        );
    });
}

#[test]
fn cached_rules_apply_the_current_predicate_and_decision() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let table = PyDict::new(py);
        let adoption = PyDict::new(py);
        let admission = PyDict::new(py);
        table.set_item("adoption", &adoption)?;
        table.set_item("admission", &admission)?;
        admission.set_item("decision", "ra")?;
        let lookup = table.getattr("__getitem__")?;
        let check = |value: &Bound<'_, PyAny>| {
            require(
                &lookup,
                PyString::new(py, "adoption").as_any(),
                PyString::new(py, "test").as_any(),
                value,
                PyString::new(py, "rejected").as_any(),
                PyString::new(py, "word").as_any(),
            )
        };
        let word = PyString::new(py, "word");
        adoption.set_item("test", "equal")?;
        check(word.as_any())?;
        adoption.set_item("test", "literal-false")?;
        check(PyBool::new(py, false).as_any())?;
        let zero = 0i32.into_pyobject(py)?;
        let err = check(zero.as_any()).unwrap_err();
        assert_eq!(err.value(py).to_string(), "rejected");
        adoption.set_item("test", "pattern w.*d")?;
        check(word.as_any())?;
        assert!(check(PyString::new(py, "words").as_any()).is_err());
        adoption.set_item("test", "0")?;
        check(zero.as_any())?;
        admission.set_item("decision", "ar")?;
        assert!(check(zero.as_any()).is_err());
        check(word.as_any())?;
        Ok(())
    })
    .unwrap();
}

#[pyclass]
struct Replacement;

#[pymethods]
impl Replacement {
    fn __eq__(&self, name: &str) -> PyResult<bool> {
        if name == "equal" {
            return Ok(false);
        }
        Err(PyValueError::new_err(format!("compare {name}")))
    }
}

#[pyfunction]
fn check_executable_call(
    group: &str,
    rule: &str,
    actual: &str,
    message: &str,
    expected: &str,
) -> PyResult<()> {
    assert_eq!((group, rule), ("adoption", "executable"));
    assert_eq!((actual, expected), ("actual", "expected"));
    assert_eq!(
        message,
        "chrono-pr 1 for linux has actual, expected expected"
    );
    Err(PyValueError::new_err("untrusted executable"))
}

#[test]
fn mutable_opcodes_propagate_python_exceptions() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let value = Bound::new(py, Replacement)?;
        let result = predicate(value.as_any());
        let error = result.err().expect("comparison must raise");
        assert_eq!(error.value(py).to_string(), "compare literal-false");
        let module = pyo3::wrap_pymodule!(host_policy)(py);
        let exported = module.bind(py);
        let lookup = wrap_pyfunction!(check_executable_call, py)?;
        let error = exported
            .getattr("executable")?
            .call1((lookup, "actual", "expected", "1", "linux"))
            .unwrap_err();
        assert_eq!(error.value(py).to_string(), "untrusted executable");
        Ok(())
    })
    .unwrap();
}

#[test]
fn first_error_stops_iteration_and_comparison_hooks() {
    use pyo3::exceptions::PyTypeError;

    Python::initialize();
    Python::attach(|py| {
        let mut rows = PythonRows([Ok(()), Err(PyTypeError::new_err("first")), Ok(())].into_iter());
        let failure = decision::fill(&mut rows).unwrap_err();
        assert_eq!(failure.value(py).to_string(), "first");
        assert_eq!(rows.0.len(), 1);
        let bad = PyString::new(py, "0020 110000 not-hex\n[]");
        let error = host_values(py, bad.as_any()).unwrap_err();
        assert!(error.is_instance_of::<PyValueError>(py));
        assert!(error.value(py).to_string().contains("chr()"));
    });

    let result = decision::classify(
        false,
        || panic!("no encoding for a replacement object"),
        || Ok(false),
        || Err("comparison"),
        || panic!("must stop on error"),
    );
    assert_eq!(result.err(), Some("comparison"));
    let result = decision::admit(true, |_| Err("lookup"), || panic!("original error lost"));
    assert_eq!(result, Err("lookup"));
}

#[test]
fn projection_and_rule_split_use_the_real_table() {
    Python::initialize();
    Python::attach(|py| -> PyResult<()> {
        let path = py
            .import("pathlib")?
            .getattr("Path")?
            .call1(("../installer_storage.rs",))?;
        let name = PyString::new(py, "adoption_projection");
        let raw = projection(name.as_any(), &path)?;
        let data = PyDict::new(py);
        data.set_item(name, raw)?;
        let group = PyString::new(py, "adoption");
        let lookup = data.getattr("__getitem__")?;
        let result = rules(group.as_any(), &lookup)?;
        assert!(result.get_item("executable")?.eq("equal")?);
        assert!(
            result
                .get_item("tag")?
                .eq(r"pattern v\d+\.\d+\.\d+(?:-alpha\.\d+)?")?
        );
        data.set_item("adoption_projection", "no-value")?;
        assert!(
            rules(group.as_any(), &lookup)
                .unwrap_err()
                .is_instance_of::<PyValueError>(py)
        );
        Ok(())
    })
    .unwrap();
}
