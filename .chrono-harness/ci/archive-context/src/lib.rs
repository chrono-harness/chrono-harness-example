#![cfg(feature = "embedded")]
//! Python supplies its standard JSON, environment, filesystem and diagnostic APIs.
//! Rust runs the public archive and decides which check or operation happens next.
mod driver;
pub mod policy;
mod python_trace;

#[cfg(test)]
#[path = "../tests/python.rs"]
mod python_tests;

use driver::{Archive, Stage};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};
use python_trace::{ArchiveFailure, Site};
use std::path::Path;

type ResultAt<T> = Result<T, ArchiveFailure>;

trait AtSite<T> {
    fn at(self, site: Site) -> ResultAt<T>;
}

impl<T> AtSite<T> for PyResult<T> {
    // verus-boundary 13041d3908e3818d188a0891fd8518c50b6d850029847b3ac74403c9a7eb5dd5 Attach a diagnostic location to a Python exception.
    fn at(self, site: Site) -> ResultAt<T> {
        self.map_err(|error| ArchiveFailure { error, site })
    }
}

// verus-boundary c26964304f4bacff868c34728e933eda30ac41945050485975a4eb88794a50e9 Bind the verified require rejection to Python ValueError.
fn required(result: bool, message: &'static str) -> ResultAt<()> {
    policy::require(result, (), || ArchiveFailure {
        error: PyValueError::new_err(message),
        site: Site::Rejected,
    })
}

// verus-boundary c98ebc0d2cd56bd7944f813f2f4950c213bc78976f13679c5c781f3eceb50ec1 Read and encode a Python string for require and valid_oid.
fn oid(
    context: &Bound<'_, PyAny>,
    field: &'static str,
    key: Site,
    wrong_type: Site,
    message: &'static str,
) -> ResultAt<()> {
    let value = context.get_item(field).at(key)?;
    policy::require(value.is_instance_of::<PyString>(), (), || ArchiveFailure {
        error: PyTypeError::new_err("expected string or bytes-like object"),
        site: wrong_type,
    })?;
    let encoded = value
        .call_method1("encode", ("utf-8", "surrogatepass"))
        .at(key)?;
    let bytes: Vec<u8> = encoded.extract().at(key)?;
    required(policy::valid_oid(&bytes), message)
}

struct PythonArchive<'py> {
    py: Python<'py>,
    environment: Bound<'py, PyAny>,
    raw: Bound<'py, PyBytes>,
    context: Bound<'py, PyAny>,
}

impl Archive for PythonArchive<'_> {
    type Error = ArchiveFailure;

    // verus-boundary ae52f16c6b2def36e9d207e6b6f16267dc3c3ee22d2f35da49006944cd023c1a Supply Python field comparisons and I/O callbacks to the verified stage dispatch.
    fn attempt(&mut self, stage: Stage) -> ResultAt<()> {
        let py = self.py;
        let context = &self.context;
        driver::dispatch(
            stage,
            || {
                required(
                    context
                        .get_item("schema_version")
                        .and_then(|v| v.eq(2))
                        .at(Site::Schema)?,
                    "expected full check context schema 2",
                )
            },
            || {
                required(
                    context
                        .get_item("operation")
                        .and_then(|v| v.eq("validate.delta"))
                        .at(Site::Operation)?,
                    "expected full check context schema 2",
                )
            },
            || {
                oid(
                    context,
                    "base",
                    Site::Base,
                    Site::BaseType,
                    "invalid fixed base",
                )
            },
            || {
                oid(
                    context,
                    "candidate",
                    Site::Candidate,
                    Site::CandidateType,
                    "invalid fixed candidate",
                )
            },
            || {
                let base = context.get_item("base").at(Site::Base)?;
                let tip = context
                    .get_item("dev_tip")
                    .and_then(|v| base.eq(v))
                    .at(Site::Tip)?;
                required(tip, "the development tip differs from the base")
            },
            || {
                py.import("pathlib")
                    .and_then(|m| m.getattr("Path"))
                    .and_then(|class| class.call1(("context.json",)))
                    .and_then(|path| path.call_method1("write_bytes", (&self.raw,)))
                    .at(Site::WriteContext)?;
                Ok(())
            },
            || self.publish_name(),
            || {
                let digest = policy::context_sha256(self.raw.as_bytes());
                py.import("builtins")
                    .and_then(|m| m.call_method1("print", ("Context SHA-256", digest)))
                    .at(Site::PrintDigest)?;
                Ok(())
            },
        )
    }
}

impl PythonArchive<'_> {
    // verus-boundary e6b64046eb6166ddd699349174c880b64e580b5d4947a4b3b2a79a52128a2a8a Read GITHUB_OUTPUT and enter the Python file context.
    fn publish_name(&self) -> ResultAt<()> {
        let py = self.py;
        let environment = &self.environment;
        let output_path = environment
            .get_item("GITHUB_OUTPUT")
            .at(Site::OutputVariable)?;
        let builtins = py.import("builtins").at(Site::OpenOutput)?;
        let options = PyDict::new(py);
        options.set_item("encoding", "utf-8").at(Site::OpenOutput)?;
        let output = builtins
            .getattr("open")
            .and_then(|open| open.call((output_path, "a"), Some(&options)))
            .at(Site::OpenOutput)?;
        output.call_method0("__enter__").at(Site::OpenOutput)?;
        self.publish_entered(&output, builtins.as_any())
    }

    // verus-boundary 4c2d914cf044abcd8989c2756200c51b9f76f1e828d8758a9121e57026ce2c25 Bind verified close_output to Python __exit__ and exception chaining.
    fn publish_entered(
        &self,
        output: &Bound<'_, PyAny>,
        builtins: &Bound<'_, PyAny>,
    ) -> ResultAt<()> {
        let py = self.py;
        let published = self.print_name(output, builtins);
        driver::close_output(
            published,
            || {
                output
                    .call_method1("__exit__", (py.None(), py.None(), py.None()))
                    .map(|_| ())
                    .at(Site::CloseOutput)
            },
            |failure| {
                let error = &failure.error;
                output
                    .call_method1(
                        "__exit__",
                        (error.get_type(py), error.value(py), error.traceback(py)),
                    )
                    .map(|_| ())
                    .map_err(|replacement| {
                        replacement
                            .value(py)
                            .setattr("__context__", error.value(py))
                            .err()
                            .unwrap_or(replacement)
                    })
                    .at(Site::CloseOutput)
            },
        )
    }

    // verus-boundary daf3bb0cd61c49c544f515998906b349aeae00849daca281292a1ad2c98646f0 Construct the Python print call with the decoded candidate, base and output sink.
    fn print_name(&self, output: &Bound<'_, PyAny>, builtins: &Bound<'_, PyAny>) -> ResultAt<()> {
        let print = builtins.getattr("print").at(Site::Publish)?;
        let sink = PyDict::new(self.py);
        sink.set_item("file", output).at(Site::Publish)?;
        let candidate: String = self
            .context
            .get_item("candidate")
            .and_then(|v| v.extract())
            .at(Site::Publish)?;
        let base: String = self
            .context
            .get_item("base")
            .and_then(|v| v.extract())
            .at(Site::Publish)?;
        print
            .call(
                (format!("name=full-round-{candidate}-{base}"),),
                Some(&sink),
            )
            .map(|_| ())
            .at(Site::Publish)
    }
}

// verus-boundary 8e44f3f33b14f40b97589ee86afb62f68a978332b11ed3915b0c72c87d40a5ca Read the environment and decode JSON for run_archive.
fn preserve(py: Python<'_>) -> ResultAt<()> {
    let environment = py
        .import("os")
        .and_then(|os| os.getattr("environ"))
        .at(Site::Input)?;
    let raw = environment
        .get_item("FULL_CONTEXT")
        .at(Site::Input)?
        .call_method1("encode", ("utf-8",))
        .at(Site::Encode)?;
    let context = py
        .import("json")
        .and_then(|json| json.call_method1("loads", (&raw,)))
        .at(Site::Decode)?;
    let raw = raw
        .cast_into::<PyBytes>()
        .expect("str.encode returns bytes");
    driver::run_archive(&mut PythonArchive {
        py,
        environment,
        raw,
        context,
    })
}

#[pyfunction]
// verus-boundary 266d3e4e969e322c0b155c8e62b9991eae8e97be75007f46a4c19daf1fef8cee Bind driver report to Python traceback rendering.
fn run(py: Python<'_>, entry: &str) -> PyResult<u8> {
    driver::report(preserve(py), |failure| {
        failure.display(py, Path::new(entry))
    })
}

#[pymodule]
// verus-boundary a7948e9f5f48a7ab6651ed6b4f89c28c9b40cc42fc388b833a82c9c2b3e0785f Export run through the PyO3 module API.
fn archive_context_host(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(run, module)?)?;
    Ok(())
}
