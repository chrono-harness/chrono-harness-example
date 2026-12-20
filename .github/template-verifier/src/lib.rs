//! Run the installed Copier, TOML reader and subprocess API in the calling interpreter.
mod diagnostics;
mod driver;
mod policy;
mod render;

#[cfg(test)]
#[path = "../tests/python.rs"]
mod python_tests;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PySet};

const MANIFEST: &str = ".config/mise/conf.d/chrono-harness.toml";

struct Host<'py> {
    py: Python<'py>,
    globals: Bound<'py, PyDict>,
    rendered: Bound<'py, PyAny>,
}

impl<'py> Host<'py> {
    // verus-boundary 5e9a12b4a794bfac5cc956ed9e86761cf82c9bf828149ca0df95c3a662f2c4a8 Borrow the calling interpreter and retain globals and destination handles.
    fn new(rendered: &Bound<'py, PyAny>, globals: &Bound<'py, PyDict>) -> Self {
        Self {
            py: globals.py(),
            globals: globals.clone(),
            rendered: rendered.clone(),
        }
    }
    // verus-boundary 8124b02c11630ecd67bcf20aa9b9af025c3b44ba87289270bd622f0ac13845a3 Retrieve a Python global or construct its KeyError.
    fn get(&self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        self.globals
            .get_item(name)?
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(name.to_owned()))
    }
    // verus-boundary ff45784d6c9e2fd87f31f1d49714afdca4952885db2d176372ba5ec8413184e6 Read the supplied path and call the registered Python TOML parser.
    fn toml(&self, path: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.get("tomllib")?
            .call_method1("loads", (path.call_method0("read_text")?,))
    }
    // verus-boundary 41ffa84218e8dac0c902a6eb27b097bb3c45228a357bfbb8de92c7bca0a3f429 Supply the Python adoption predicate with the arguments selected by optional.
    fn require(
        &self,
        rule: &str,
        value: &Bound<'py, PyAny>,
        error: &str,
        expected: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<()> {
        let require = self.get("require_adoption")?;
        policy::optional(
            expected,
            |other| require.call1((rule, value, error, other)),
            || require.call1((rule, value, error)),
        )?;
        Ok(())
    }
    // verus-boundary eaf8fb3fa892c4dc2f7f5e1002e2930c2eac6672d4de2905a3d9fc99ccbb373e Write the status message with the interpreter's built-in print.
    fn print(&self, value: String) -> PyResult<()> {
        self.py
            .import("builtins")?
            .call_method1("print", (value,))?;
        Ok(())
    }
}

// verus-boundary b2eebb17583b6de88f585981cde79c8fed47be4594e812abfe02f7372eae06a2 Call pathlib's native path join operator.
fn file<'py>(root: &Bound<'py, PyAny>, path: &str) -> PyResult<Bound<'py, PyAny>> {
    root.call_method1("__truediv__", (path,))
}

#[pyfunction]
// verus-boundary 5b49ead62939102cd99dffed4b2053f172eeac97d926d194dbb6b313fc7ca6df Collect Python regex matches and bind substitution and ValueError to pin.
fn normalize<'py>(
    pattern: &Bound<'py, PyAny>,
    workflow: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = pattern.py();
    let pins = PySet::empty(py)?;
    pattern
        .call_method1("findall", (workflow,))?
        .try_iter()?
        .try_for_each(|found| pins.add(found?.get_item(1)?))?;
    policy::pin(
        pins.len(),
        || pattern.call_method1("sub", (PyBytes::new(py, br"\g<1>PIN"), workflow)),
        || {
            PyValueError::new_err(
                "expected one fixed chrono-host-release reference throughout the roadmap",
            )
        },
    )
}

#[pyfunction]
// verus-boundary 8512c838134de8b5e26b6a47958224ba5cc4f16ff43786a6ad1151d1606e4852 Expose the rendered path and globals to Host::verify through PyO3.
fn verify(rendered: &Bound<'_, PyAny>, globals: &Bound<'_, PyDict>) -> PyResult<()> {
    Host::new(rendered, globals).verify()
}

#[pyfunction]
// verus-boundary d9b5cef7cc3ef5df4c5dd21714f609b423e96f7316931629fe774927a8238f97 Expose the destination and interpreter globals to the installation driver.
fn install_diagnostics(rendered: &Bound<'_, PyAny>, globals: &Bound<'_, PyDict>) -> PyResult<()> {
    Host::new(rendered, globals).install_diagnostics()
}

#[pymodule]
// verus-boundary ad1926f83db32d519f4d4eb2e13a349958044f53201212eb5fb5b0e6c346b6c7 Export the three PyO3 methods to the template workflow.
fn template_verifier(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(normalize, module)?)?;
    module.add_function(wrap_pyfunction!(verify, module)?)?;
    module.add_function(wrap_pyfunction!(install_diagnostics, module)?)?;
    Ok(())
}
