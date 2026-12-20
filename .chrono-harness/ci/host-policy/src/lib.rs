//! Python supplies its own Unicode, JSON, regular expression and object comparison semantics.
mod decision;

#[cfg(test)]
#[path = "../tests/contract.rs"]
mod contract;

use decision::Predicate;
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyList, PyString};

struct PythonRows<I>(I);

impl<I: Iterator<Item = PyResult<()>>> decision::Rows for PythonRows<I> {
    type Error = PyErr;

    // verus-boundary 5e89f4b1a60ce4728ebc96805766fbbd8f9e035e8aa44f81f7b04cea1167ff25 Read the next Python split iterator result, including exceptions and EOF.
    fn advance(&mut self) -> Option<PyResult<()>> {
        self.0.next()
    }
}

#[pyfunction]
// verus-boundary 742ce9650869e6786bd88e6274da06ac71a9e019009a817dcd17c8ebd43adc29 Read UTF-8 text and split the literal macro body using Python's string API.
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
// verus-boundary 5dfd9355262a7afd43bcad85b9403d6b9fd12167577b4c319cf5b37584f49bf7 Bind check_rows and fill to Python split, hexadecimal conversion, Unicode and JSON.
fn host_values<'py>(py: Python<'py>, raw: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let split = raw.call_method0("splitlines")?;
    let rows = split.cast::<PyList>()?;
    decision::check_rows(
        rows.len(),
        |n| PyValueError::new_err(format!("not enough values to unpack (expected 2, got {n})")),
        || PyValueError::new_err("too many values to unpack (expected 2)"),
    )?;
    let whitespace = rows.get_item(0)?;
    let chars = PyList::empty(py);
    let builtins = py.import("builtins")?;
    let pieces = whitespace.call_method0("split")?.try_iter()?;
    decision::fill(&mut PythonRows(pieces.map(|piece| {
        let n = builtins.call_method1("int", (piece?, 16))?;
        chars.append(builtins.call_method1("chr", (n,))?)
    })))?;
    let trim = PyString::new(py, "").call_method1("join", (chars,))?;
    let cases = py
        .import("json")?
        .call_method1("loads", (rows.get_item(1)?,))?;
    Ok((whitespace, trim, cases).into_pyobject(py)?.into_any())
}

#[pyfunction]
// verus-boundary 65e6ca2790dc2f58a998897accad39886db35406f9712307b0fe3f1989143708 Bind fill to Python splitlines, pair splitting and dictionary construction.
fn rules<'py>(
    group: &Bound<'py, PyAny>,
    lookup: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = group.py();
    let projection = lookup.call1((group.add("_projection")?,))?;
    let pairs = PyList::empty(py);
    let lines = projection.call_method0("splitlines")?.try_iter()?;
    decision::fill(&mut PythonRows(
        lines.map(|line| pairs.append(line?.call_method1("split", (" ", 1))?)),
    ))?;
    py.get_type::<PyDict>().call1((pairs,))
}

// verus-boundary 5cdd17177bce883a4d1a4af3cfb6d3ad9cad283063664238e1105c4aaa8910ce Provide Python exact type, encoding and comparison hooks to classify.
fn predicate(instruction: &Bound<'_, PyAny>) -> PyResult<Predicate> {
    // The cached rules dictionary is mutable. Replacement values can have
    // Python comparison hooks which raise exceptions or have side effects.
    decision::classify(
        instruction.is_exact_instance_of::<PyString>(),
        || {
            let encoded = instruction
                .call_method1("encode", ("utf-8", "surrogatepass"))?
                .cast_into::<PyBytes>()?;
            Ok(decision::predicate(encoded.as_bytes()))
        },
        || instruction.eq("equal"),
        || instruction.eq("literal-false"),
        || {
            instruction
                .call_method1("startswith", ("pattern ",))?
                .is_truthy()
        },
    )
}

#[pyfunction]
// verus-boundary ff7bbc1254686c884a4345d564205b3d8a31218a3236553f1875c034b79a3e81 Supply Python equality, singleton, regex, JSON and table lookups to evaluate and admit.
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
    let accepted = decision::evaluate(
        predicate(&instruction)?,
        || observed.rich_compare(expected, CompareOp::Eq),
        || {
            Ok(PyBool::new(py, observed.is(&PyBool::new(py, false)))
                .to_owned()
                .into_any())
        },
        || {
            let pattern = instruction.call_method1("removeprefix", ("pattern ",))?;
            py.import("re")?
                .call_method1("fullmatch", (pattern, observed))
        },
        || {
            let required = py.import("json")?.call_method1("loads", (&instruction,))?;
            observed.rich_compare(required, CompareOp::Eq)
        },
    )?;
    let decisions = lookup.call1(("admission",))?.get_item("decision")?;
    decision::admit(
        accepted.is_truthy()?,
        |index| decisions.get_item(PyBool::new(py, index))?.ne("a"),
        || {
            py.get_type::<PyValueError>()
                .call1((error,))
                .map(PyErr::from_value)
                .unwrap_or_else(|err| err)
        },
    )
}

#[pyfunction]
// verus-boundary 1cc0662b0f81347e4c086af168be7201af579d035c9986d17b1ed620d0c0efde Format the installed component diagnostic and invoke the Python policy callback.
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
// verus-boundary 7adb5fa0c05058cf2bc43c5d86906c1e5a2472194330c4494612ac67ec793e73 Export the host functions through the PyO3 module API.
fn host_policy(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(projection, module)?)?;
    module.add_function(wrap_pyfunction!(host_values, module)?)?;
    module.add_function(wrap_pyfunction!(rules, module)?)?;
    module.add_function(wrap_pyfunction!(require, module)?)?;
    module.add_function(wrap_pyfunction!(executable, module)?)?;
    Ok(())
}
