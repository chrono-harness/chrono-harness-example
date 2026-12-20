//! Source positions exposed by the original archive command. The interpreter
//! formats its own standard-library frames, exception text and position markers.
use vstd::prelude::*;

#[cfg(test)]
#[path = "../tests/trace.rs"]
mod tests;

verus! {

#[derive(Clone, Copy)]
pub enum Site {
    Input,
    Encode,
    Decode,
    Rejected,
    Schema,
    Operation,
    Base,
    BaseType,
    Candidate,
    CandidateType,
    Tip,
    WriteContext,
    OutputVariable,
    OpenOutput,
    CloseOutput,
    Publish,
    PrintDigest,
}

#[derive(Clone, Copy)]
struct Frame {
    line: usize,
    function: &'static str,
    source: &'static str,
    expression: &'static str,
}

const INPUT: &str = r#"raw = os.environ["FULL_CONTEXT"].encode("utf-8")"#;
const FILE: &str = r#"with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:"#;
const BASE: &str = r#"        "B": (lambda: valid_oid(context["base"]), "invalid fixed base"),"#;
const CANDIDATE: &str =
    r#"        "C": (lambda: valid_oid(context["candidate"]), "invalid fixed candidate"),"#;

const CALL: Frame = Frame {
    line: 10, function: "<module>",
    source: "context = full_context(raw)",
    expression: "full_context(raw)",
};
const EVALUATE: Frame = Frame {
    line: 71, function: "full_context",
    source: "        if not observes_valid():",
    expression: "observes_valid()",
};
const TYPE: Frame = Frame {
    line: 54, function: "valid_oid",
    source: r#"        raise TypeError("expected string or bytes-like object")"#,
    expression: "",
};
const READ: Frame = Frame {
    line: 9, function: "<module>",
    source: INPUT,
    expression: r#"os.environ["FULL_CONTEXT"]"#,
};
const ENCODE: Frame = Frame {
    line: 9, function: "<module>",
    source: INPUT,
    expression: r#"os.environ["FULL_CONTEXT"].encode("utf-8")"#,
};
const DECODE: Frame = Frame {
    line: 59, function: "full_context",
    source: "    context = json.loads(raw)",
    expression: "json.loads(raw)",
};
const REJECTED: Frame = Frame {
    line: 72, function: "full_context",
    source: "            raise ValueError(error)",
    expression: "",
};
const SCHEMA: Frame = Frame {
    line: 62, function: "<lambda>",
    source: r#"        "S": (lambda: context["schema_version"] == int(SCHEMA), schema_error),"#,
    expression: r#"context["schema_version"]"#,
};
const OPERATION: Frame = Frame {
    line: 63, function: "<lambda>",
    source: r#"        "O": (lambda: context["operation"] == OPERATION, schema_error),"#,
    expression: r#"context["operation"]"#,
};
const BASE_KEY: Frame = Frame {
    line: 64, function: "<lambda>",
    source: BASE,
    expression: r#"context["base"]"#,
};
const BASE_TYPE: Frame = Frame {
    line: 64, function: "<lambda>",
    source: BASE,
    expression: r#"valid_oid(context["base"])"#,
};
const CANDIDATE_KEY: Frame = Frame {
    line: 65, function: "<lambda>",
    source: CANDIDATE,
    expression: r#"context["candidate"]"#,
};
const CANDIDATE_TYPE: Frame = Frame {
    line: 65, function: "<lambda>",
    source: CANDIDATE,
    expression: r#"valid_oid(context["candidate"])"#,
};
const TIP: Frame = Frame {
    line: 66, function: "<lambda>",
    source: r#"        "T": (lambda: context["base"] == context["dev_tip"],"#,
    expression: r#"context["dev_tip"]"#,
};
const WRITE: Frame = Frame {
    line: 11, function: "<module>",
    source: r#"Path("context.json").write_bytes(raw)"#,
    expression: r#"Path("context.json").write_bytes(raw)"#,
};
const OUTPUT: Frame = Frame {
    line: 12, function: "<module>",
    source: FILE,
    expression: r#"os.environ["GITHUB_OUTPUT"]"#,
};
const OPEN: Frame = Frame {
    line: 12, function: "<module>",
    source: FILE,
    expression: r#"open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8")"#,
};
const CLOSE: Frame = Frame {
    line: 12, function: "<module>",
    source: FILE,
    expression: "",
};
const PUBLISH: Frame = Frame {
    line: 13, function: "<module>",
    source: r#"    print("name=full-round-" + context["candidate"] + "-" + context["base"], file=output)"#,
    expression: "",
};
const DIGEST: Frame = Frame {
    line: 14, function: "<module>",
    source: r#"print("Context SHA-256", hashlib.sha256(raw).hexdigest())"#,
    expression: "",
};

// CPython 3.14 attributes a failing context-manager exit to its expression.
impl Site {
    fn frames(self, minor: u32) -> (out: Vec<Frame>)
        ensures out@ == match self {
            Site::Input => seq![READ],
            Site::Encode => seq![ENCODE],
            Site::Decode => seq![CALL, DECODE],
            Site::Rejected => seq![CALL, REJECTED],
            Site::Schema => seq![CALL, EVALUATE, SCHEMA],
            Site::Operation => seq![CALL, EVALUATE, OPERATION],
            Site::Base => seq![CALL, EVALUATE, BASE_KEY],
            Site::BaseType => seq![CALL, EVALUATE, BASE_TYPE, TYPE],
            Site::Candidate => seq![CALL, EVALUATE, CANDIDATE_KEY],
            Site::CandidateType => seq![CALL, EVALUATE, CANDIDATE_TYPE, TYPE],
            Site::Tip => seq![CALL, EVALUATE, TIP],
            Site::WriteContext => seq![WRITE],
            Site::OutputVariable => seq![OUTPUT],
            Site::OpenOutput => seq![OPEN],
            Site::CloseOutput => if minor >= 14 { seq![OPEN] } else { seq![CLOSE] },
            Site::Publish => seq![PUBLISH],
            Site::PrintDigest => seq![DIGEST],
        },
    {
        match self {
            Site::Input => vec![READ],
            Site::Encode => vec![ENCODE],
            Site::Decode => vec![CALL, DECODE],
            Site::Rejected => vec![CALL, REJECTED],
            Site::Schema => vec![CALL, EVALUATE, SCHEMA],
            Site::Operation => vec![CALL, EVALUATE, OPERATION],
            Site::Base => vec![CALL, EVALUATE, BASE_KEY],
            Site::BaseType => vec![CALL, EVALUATE, BASE_TYPE, TYPE],
            Site::Candidate => vec![CALL, EVALUATE, CANDIDATE_KEY],
            Site::CandidateType => vec![CALL, EVALUATE, CANDIDATE_TYPE, TYPE],
            Site::Tip => vec![CALL, EVALUATE, TIP],
            Site::WriteContext => vec![WRITE],
            Site::OutputVariable => vec![OUTPUT],
            Site::OpenOutput => vec![OPEN],
            Site::CloseOutput => if minor >= 14 { vec![OPEN] } else { vec![CLOSE] },
            Site::Publish => vec![PUBLISH],
            Site::PrintDigest => vec![DIGEST],
        }
    }
}

fn positions<E, P: FnOnce() -> Result<bool, E>>(minor: u32, probe: P) -> (out: Result<bool, E>)
    requires minor >= 11 ==> probe.requires(()),
    ensures if minor >= 11 { probe.ensures((), out) } else { out == Ok(false) },
{
    if minor >= 11 { probe() } else { Ok(false) }
}

fn position_row<E>(row: Result<bool, E>) -> (out: Option<Result<bool, E>>)
    ensures out == match row {
        Ok(false) => None,
        Ok(true) => Some(Ok(true)),
        Err(e) => Some(Err(e)),
    },
{
    match row {
        Ok(false) => None,
        other => Some(other),
    }
}

impl Frame {
    fn filename<T>(self, entry: T, decisions: T) -> (name: T)
        ensures name == if self.function@ == "<module>"@ { entry } else { decisions },
    {
        if self.function == "<module>" { entry } else { decisions }
    }

    fn columns<E, F: FnOnce() -> Result<(), E>>(self, enabled: bool, set: F) -> (out: Result<(), E>)
        requires set.requires(()),
        ensures if enabled && self.expression@.len() > 0 { set.ensures((), out) } else { out == Ok(()) },
    {
        if enabled && !self.expression.is_empty() { set() } else { Ok(()) }
    }
}

fn append_frames<E, F: Fn(Frame) -> Result<(), E>>(frames: Vec<Frame>, append: F) -> (out: Result<(), E>)
    requires forall|frame: Frame| append.requires((frame,)),
    ensures match out {
        Ok(()) => forall|j: int| 0 <= j < frames.len() ==> append.ensures((#[trigger] frames@[j],), Ok(())),
        Err(e) => exists|i: int| 0 <= i < frames.len() && append.ensures((#[trigger] frames@[i],), Err(e))
            && forall|j: int| 0 <= j < i ==> append.ensures((#[trigger] frames@[j],), Ok(())),
    },
{
    let mut i = 0usize;
    while i < frames.len()
        invariant i <= frames.len(),
            forall|frame: Frame| append.requires((frame,)),
            forall|j: int| 0 <= j < i ==> append.ensures((#[trigger] frames@[j],), Ok(())),
        decreases frames.len() - i,
    {
        append(frames[i])?;
        i += 1;
    }
    Ok(())
}

}

#[cfg(not(verus_keep_ghost))]
use pyo3::prelude::*;
#[cfg(not(verus_keep_ghost))]
use pyo3::types::{PyDict, PyList};
#[cfg(not(verus_keep_ghost))]
use std::path::Path;

#[cfg(not(verus_keep_ghost))]
pub struct ArchiveFailure {
    pub error: PyErr,
    pub site: Site,
}

#[cfg(not(verus_keep_ghost))]
impl ArchiveFailure {
    // verus-boundary be046a0c6a7e303aaf30c782ea366df0a1edefc682c1787b4229146a23e0024f Bind Python co_positions, FrameSummary, the original exception stack and stderr to frames, position_row, columns and append_frames.
    pub fn display(self, py: Python<'_>, entry: &Path) -> PyResult<()> {
        let traceback = py.import("traceback")?;
        let sys = py.import("sys")?;
        let report = traceback.getattr("TracebackException")?.call1((
            self.error.get_type(py),
            self.error.value(py),
            self.error.traceback(py),
        ))?;
        let original = report.getattr("stack")?;
        let minor: u32 = sys.getattr("version_info")?.getattr("minor")?.extract()?;
        let positions = positions(minor, || -> PyResult<bool> {
            let code = py.import("builtins")?.getattr("compile")?.call1((
                "value[0]",
                "<archive location>",
                "eval",
            ))?;
            code.call_method0("co_positions")?
                .try_iter()?
                .find_map(|row| position_row(row.and_then(|r| r.get_item(2)).map(|v| !v.is_none())))
                .unwrap_or(Ok(false))
        })?;
        let module_filename = py.import("os")?.call_method1("fsdecode", (entry,))?;
        let decisions = entry.with_file_name("host_decisions.py");
        let decisions_filename = py.import("os")?.call_method1("fsdecode", (decisions,))?;
        let frames = PyList::empty(py);
        append_frames(self.site.frames(minor), |frame| -> PyResult<()> {
            let filename = frame.filename(&module_filename, &decisions_filename);
            let kwargs = PyDict::new(py);
            kwargs.set_item("lookup_line", false)?;
            kwargs.set_item("line", format!("{}\n", frame.source))?;
            frame.columns(positions, || -> PyResult<()> {
                let start = frame
                    .source
                    .find(frame.expression)
                    .expect("diagnostic expression is part of its source line");
                kwargs.set_item("end_lineno", frame.line)?;
                kwargs.set_item("colno", start)?;
                kwargs.set_item("end_colno", start + frame.expression.len())
            })?;
            frames.append(
                traceback
                    .getattr("FrameSummary")?
                    .call((filename, frame.line, frame.function), Some(&kwargs))?,
            )
        })?;
        frames.call_method1("extend", (&original,))?;
        let stack = traceback
            .getattr("StackSummary")?
            .call_method1("from_list", (frames,))?;
        report.setattr("stack", stack)?;
        sys.getattr("stderr")?
            .call_method1("writelines", (report.call_method0("format")?,))?;
        Ok(())
    }
}
