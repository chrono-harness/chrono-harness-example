//! Python supplies its own Unicode, JSON, regular expression and object comparison semantics.
mod decision;

use decision::Predicate;
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyList, PyString};

#[pyfunction]
fn projection<'py>(
    name: &Bound<'py, PyAny>,
    source: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = name.py();
    let start = PyString::new(py, "macro_rules! {} {{\n    () => {{ r#\"")
        .call_method1("format", (name,))?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("encoding", "utf-8")?;
    source
        .call_method("read_text", (), Some(&kwargs))?
        .call_method1("split", (start, 1))?
        .get_item(1)?
        .call_method1("split", ("\"#", 1))?
        .get_item(0)
}

#[pyfunction]
fn host_values<'py>(py: Python<'py>, raw: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let split = raw.call_method0("splitlines")?;
    let rows = split.downcast::<PyList>()?;
    if rows.len() != 2 {
        let message = if rows.len() < 2 {
            format!(
                "not enough values to unpack (expected 2, got {})",
                rows.len()
            )
        } else {
            "too many values to unpack (expected 2)".to_owned()
        };
        return Err(PyValueError::new_err(message));
    }
    let whitespace = rows.get_item(0)?;
    let chars = PyList::empty(py);
    let builtins = py.import("builtins")?;
    for piece in whitespace.call_method0("split")?.try_iter()? {
        let n = builtins.call_method1("int", (piece?, 16))?;
        chars.append(builtins.call_method1("chr", (n,))?)?;
    }
    let trim = PyString::new(py, "").call_method1("join", (chars,))?;
    let cases = py
        .import("json")?
        .call_method1("loads", (rows.get_item(1)?,))?;
    Ok((whitespace, trim, cases).into_pyobject(py)?.into_any())
}

#[pyfunction]
fn rules<'py>(
    group: &Bound<'py, PyAny>,
    lookup: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = group.py();
    let projection = lookup.call1((group.add("_projection")?,))?;
    let pairs = PyList::empty(py);
    for line in projection.call_method0("splitlines")?.try_iter()? {
        pairs.append(line?.call_method1("split", (" ", 1))?)?;
    }
    py.get_type::<PyDict>().call1((pairs,))
}

fn predicate(instruction: &Bound<'_, PyAny>) -> PyResult<Predicate> {
    if instruction.is_exact_instance_of::<PyString>() {
        let encoded = instruction
            .call_method1("encode", ("utf-8", "surrogatepass"))?
            .downcast_into::<PyBytes>()?;
        return Ok(decision::predicate(encoded.as_bytes()));
    }
    // Public rules() returns a cached, mutable dict. Preserve Python comparison
    // hooks for replacement opcodes, including exceptions from custom objects.
    if instruction.eq("equal")? {
        return Ok(Predicate::Equal);
    }
    if instruction.eq("literal-false")? {
        return Ok(Predicate::LiteralFalse);
    }
    if instruction
        .call_method1("startswith", ("pattern ",))?
        .is_truthy()?
    {
        return Ok(Predicate::Pattern);
    }
    Ok(Predicate::Json)
}

#[pyfunction]
fn require<'py>(
    lookup: &Bound<'py, PyAny>,
    group: &Bound<'py, PyAny>,
    rule: &Bound<'py, PyAny>,
    observed: &Bound<'py, PyAny>,
    error: &Bound<'py, PyAny>,
    expected: &Bound<'py, PyAny>,
) -> PyResult<()> {
    let py = lookup.py();
    let instruction = lookup.call1((group,))?.get_item(rule)?;
    let accepted = match predicate(&instruction)? {
        Predicate::Equal => observed.rich_compare(expected, CompareOp::Eq)?,
        Predicate::LiteralFalse => PyBool::new(py, observed.is(&PyBool::new(py, false)))
            .to_owned()
            .into_any(),
        Predicate::Pattern => {
            let pattern = instruction.call_method1("removeprefix", ("pattern ",))?;
            py.import("re")?
                .call_method1("fullmatch", (pattern, observed))?
        }
        Predicate::Json => {
            let required = py.import("json")?.call_method1("loads", (&instruction,))?;
            observed.rich_compare(required, CompareOp::Eq)?
        }
    };
    let decisions = lookup.call1(("admission",))?.get_item("decision")?;
    let index = decision::admission_index(accepted.is_truthy()?);
    if decisions.get_item(PyBool::new(py, index != 0))?.ne("a")? {
        return Err(PyErr::from_value(
            py.get_type::<PyValueError>().call1((error,))?,
        ));
    }
    Ok(())
}

#[pyfunction]
fn executable<'py>(
    lookup: &Bound<'py, PyAny>,
    actual: &Bound<'py, PyAny>,
    expected: &Bound<'py, PyAny>,
    version: &Bound<'py, PyAny>,
    platform: &Bound<'py, PyAny>,
) -> PyResult<()> {
    let message = PyString::new(lookup.py(), "chrono-pr {} for {} has {}, expected {}")
        .call_method1("format", (version, platform, actual, expected))?;
    lookup.call1(("adoption", "executable", actual, message, expected))?;
    Ok(())
}

#[pymodule]
fn host_policy(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(projection, module)?)?;
    module.add_function(wrap_pyfunction!(host_values, module)?)?;
    module.add_function(wrap_pyfunction!(rules, module)?)?;
    module.add_function(wrap_pyfunction!(require, module)?)?;
    module.add_function(wrap_pyfunction!(executable, module)?)?;
    Ok(())
}
