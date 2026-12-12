//! Run the installed Copier, TOML reader and subprocess API in the calling interpreter.
mod diagnostics;
mod driver;
mod policy;
mod render;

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
    fn new(rendered: &Bound<'py, PyAny>, globals: &Bound<'py, PyDict>) -> Self {
        Self {
            py: globals.py(),
            globals: globals.clone(),
            rendered: rendered.clone(),
        }
    }
    fn get(&self, name: &str) -> PyResult<Bound<'py, PyAny>> {
        self.globals
            .get_item(name)?
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(name.to_owned()))
    }
    fn toml(&self, path: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        self.get("tomllib")?
            .call_method1("loads", (path.call_method0("read_text")?,))
    }
    fn require(
        &self,
        rule: &str,
        value: &Bound<'py, PyAny>,
        error: &str,
        expected: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<()> {
        let require = self.get("require_adoption")?;
        match expected {
            Some(other) => require.call1((rule, value, error, other))?,
            None => require.call1((rule, value, error))?,
        };
        Ok(())
    }
    fn print(&self, value: String) -> PyResult<()> {
        self.py
            .import("builtins")?
            .call_method1("print", (value,))?;
        Ok(())
    }
}

fn file<'py>(root: &Bound<'py, PyAny>, path: &str) -> PyResult<Bound<'py, PyAny>> {
    root.call_method1("__truediv__", (path,))
}

#[pyfunction]
fn normalize<'py>(
    pattern: &Bound<'py, PyAny>,
    workflow: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = pattern.py();
    let pins = PySet::empty(py)?;
    for found in pattern.call_method1("findall", (workflow,))?.try_iter()? {
        pins.add(found?.get_item(1)?)?;
    }
    if !policy::one_pin(pins.len()) {
        return Err(PyValueError::new_err(
            "expected one fixed chrono-host-release reference throughout the roadmap",
        ));
    }
    pattern.call_method1("sub", (PyBytes::new(py, br"\g<1>PIN"), workflow))
}

#[pyfunction]
fn verify(rendered: &Bound<'_, PyAny>, globals: &Bound<'_, PyDict>) -> PyResult<()> {
    Host::new(rendered, globals).verify()
}

#[pyfunction]
fn install_diagnostics(rendered: &Bound<'_, PyAny>, globals: &Bound<'_, PyDict>) -> PyResult<()> {
    Host::new(rendered, globals).install_diagnostics()
}

#[pymodule]
fn template_verifier(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(normalize, module)?)?;
    module.add_function(wrap_pyfunction!(verify, module)?)?;
    module.add_function(wrap_pyfunction!(install_diagnostics, module)?)?;
    Ok(())
}
