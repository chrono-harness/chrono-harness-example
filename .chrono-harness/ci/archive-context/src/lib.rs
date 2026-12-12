#![cfg(feature = "python")]
//! Python supplies its standard JSON, environment, filesystem and diagnostic APIs.
//! Rust runs the public archive and decides which check or operation happens next.
mod driver;
pub mod policy;
mod python_trace;

use driver::{Archive, Stage};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};
use python_trace::{ArchiveFailure, Site};
use sha2::{Digest, Sha256};
use std::path::Path;

type ResultAt<T> = Result<T, ArchiveFailure>;

trait AtSite<T> {
    fn at(self, site: Site) -> ResultAt<T>;
}

impl<T> AtSite<T> for PyResult<T> {
    fn at(self, site: Site) -> ResultAt<T> {
        self.map_err(|error| ArchiveFailure { error, site })
    }
}

fn required(result: bool, message: &'static str) -> ResultAt<()> {
    if result {
        Ok(())
    } else {
        Err(ArchiveFailure {
            error: PyValueError::new_err(message),
            site: Site::Rejected,
        })
    }
}

fn oid(
    context: &Bound<'_, PyAny>,
    field: &'static str,
    key: Site,
    wrong_type: Site,
) -> ResultAt<()> {
    let value = context.get_item(field).at(key)?;
    if !value.is_instance_of::<PyString>() {
        return Err(ArchiveFailure {
            error: PyTypeError::new_err("expected string or bytes-like object"),
            site: wrong_type,
        });
    }
    let encoded = value
        .call_method1("encode", ("utf-8", "surrogatepass"))
        .at(key)?;
    let bytes: Vec<u8> = encoded.extract().at(key)?;
    let message = if field == "base" {
        "invalid fixed base"
    } else {
        "invalid fixed candidate"
    };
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

    fn attempt(&mut self, stage: Stage) -> ResultAt<()> {
        let py = self.py;
        let context = &self.context;
        match stage {
            Stage::Schema => required(
                context
                    .get_item("schema_version")
                    .and_then(|v| v.eq(2))
                    .at(Site::Schema)?,
                "expected full check context schema 2",
            ),
            Stage::Operation => required(
                context
                    .get_item("operation")
                    .and_then(|v| v.eq("validate.delta"))
                    .at(Site::Operation)?,
                "expected full check context schema 2",
            ),
            Stage::Base => oid(context, "base", Site::Base, Site::BaseType),
            Stage::Candidate => oid(context, "candidate", Site::Candidate, Site::CandidateType),
            Stage::Tip => {
                let base = context.get_item("base").at(Site::Base)?;
                let tip = context
                    .get_item("dev_tip")
                    .and_then(|v| base.eq(v))
                    .at(Site::Tip)?;
                required(tip, "the development tip differs from the base")
            }
            Stage::WriteContext => {
                py.import("pathlib")
                    .and_then(|m| m.getattr("Path"))
                    .and_then(|class| class.call1(("context.json",)))
                    .and_then(|path| path.call_method1("write_bytes", (&self.raw,)))
                    .at(Site::WriteContext)?;
                Ok(())
            }
            Stage::PublishName => self.publish_name(),
            Stage::PrintDigest => {
                let digest = Sha256::digest(self.raw.as_bytes());
                py.import("builtins")
                    .and_then(|m| {
                        m.call_method1("print", ("Context SHA-256", format!("{digest:x}")))
                    })
                    .at(Site::PrintDigest)?;
                Ok(())
            }
        }
    }
}

impl PythonArchive<'_> {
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
        let print = builtins.getattr("print").at(Site::Publish)?;
        let sink = PyDict::new(py);
        sink.set_item("file", &output).at(Site::Publish)?;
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
        match print.call(
            (format!("name=full-round-{candidate}-{base}"),),
            Some(&sink),
        ) {
            Ok(_) => {
                output
                    .call_method1("__exit__", (py.None(), py.None(), py.None()))
                    .at(Site::CloseOutput)?;
            }
            Err(error) => {
                let closed = output.call_method1(
                    "__exit__",
                    (error.get_type(py), error.value(py), error.traceback(py)),
                );
                if let Err(replacement) = closed {
                    replacement
                        .value(py)
                        .setattr("__context__", error.value(py))
                        .at(Site::CloseOutput)?;
                    return Err(ArchiveFailure {
                        error: replacement,
                        site: Site::CloseOutput,
                    });
                }
                return Err(ArchiveFailure {
                    error,
                    site: Site::Publish,
                });
            }
        }
        Ok(())
    }
}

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
        .downcast_into::<PyBytes>()
        .expect("str.encode returns bytes");
    driver::run_archive(&mut PythonArchive {
        py,
        environment,
        raw,
        context,
    })
}

#[pyfunction]
fn run(py: Python<'_>, entry: &str) -> PyResult<u8> {
    match preserve(py) {
        Ok(()) => Ok(0),
        Err(failure) => {
            failure.display(py, Path::new(entry))?;
            Ok(1)
        }
    }
}

#[pymodule]
fn archive_context_host(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(run, module)?)?;
    Ok(())
}
