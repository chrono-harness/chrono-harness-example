//! Source positions exposed by the original archive command. The interpreter
//! formats its own standard-library frames, exception text and position markers.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::path::Path;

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

pub struct ArchiveFailure {
    pub error: PyErr,
    pub site: Site,
}

#[derive(Clone, Copy)]
struct Frame {
    line: usize,
    function: &'static str,
    source: &'static str,
    expression: &'static str,
}

impl Frame {
    const fn at(
        line: usize,
        function: &'static str,
        source: &'static str,
        expression: &'static str,
    ) -> Self {
        Self {
            line,
            function,
            source,
            expression,
        }
    }
}

const INPUT: &str = r#"raw = os.environ["FULL_CONTEXT"].encode("utf-8")"#;
const FILE: &str = r#"with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:"#;
const CALL: Frame = Frame::at(
    10,
    "<module>",
    "context = full_context(raw)",
    "full_context(raw)",
);
const EVALUATE: Frame = Frame::at(
    71,
    "full_context",
    "        if not observes_valid():",
    "observes_valid()",
);
const TYPE: Frame = Frame::at(
    54,
    "valid_oid",
    r#"        raise TypeError("expected string or bytes-like object")"#,
    "",
);
const BASE: &str = r#"        "B": (lambda: valid_oid(context["base"]), "invalid fixed base"),"#;
const CANDIDATE: &str =
    r#"        "C": (lambda: valid_oid(context["candidate"]), "invalid fixed candidate"),"#;

impl Site {
    fn frames(self) -> Vec<Frame> {
        use Site::*;
        match self {
            Input => vec![Frame::at(
                9,
                "<module>",
                INPUT,
                r#"os.environ["FULL_CONTEXT"]"#,
            )],
            Encode => vec![Frame::at(
                9,
                "<module>",
                INPUT,
                r#"os.environ["FULL_CONTEXT"].encode("utf-8")"#,
            )],
            Decode => vec![
                CALL,
                Frame::at(
                    59,
                    "full_context",
                    "    context = json.loads(raw)",
                    "json.loads(raw)",
                ),
            ],
            Rejected => vec![
                CALL,
                Frame::at(
                    72,
                    "full_context",
                    "            raise ValueError(error)",
                    "",
                ),
            ],
            Schema => vec![
                CALL,
                EVALUATE,
                Frame::at(
                    62,
                    "<lambda>",
                    r#"        "S": (lambda: context["schema_version"] == int(SCHEMA), schema_error),"#,
                    r#"context["schema_version"]"#,
                ),
            ],
            Operation => vec![
                CALL,
                EVALUATE,
                Frame::at(
                    63,
                    "<lambda>",
                    r#"        "O": (lambda: context["operation"] == OPERATION, schema_error),"#,
                    r#"context["operation"]"#,
                ),
            ],
            Base => vec![
                CALL,
                EVALUATE,
                Frame::at(64, "<lambda>", BASE, r#"context["base"]"#),
            ],
            BaseType => vec![
                CALL,
                EVALUATE,
                Frame::at(64, "<lambda>", BASE, r#"valid_oid(context["base"])"#),
                TYPE,
            ],
            Candidate => vec![
                CALL,
                EVALUATE,
                Frame::at(65, "<lambda>", CANDIDATE, r#"context["candidate"]"#),
            ],
            CandidateType => vec![
                CALL,
                EVALUATE,
                Frame::at(
                    65,
                    "<lambda>",
                    CANDIDATE,
                    r#"valid_oid(context["candidate"])"#,
                ),
                TYPE,
            ],
            Tip => vec![
                CALL,
                EVALUATE,
                Frame::at(
                    66,
                    "<lambda>",
                    r#"        "T": (lambda: context["base"] == context["dev_tip"],"#,
                    r#"context["dev_tip"]"#,
                ),
            ],
            WriteContext => vec![Frame::at(
                11,
                "<module>",
                r#"Path("context.json").write_bytes(raw)"#,
                r#"Path("context.json").write_bytes(raw)"#,
            )],
            OutputVariable => vec![Frame::at(
                12,
                "<module>",
                FILE,
                r#"os.environ["GITHUB_OUTPUT"]"#,
            )],
            OpenOutput => vec![Frame::at(
                12,
                "<module>",
                FILE,
                r#"open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8")"#,
            )],
            CloseOutput => vec![Frame::at(12, "<module>", FILE, "")],
            Publish => vec![Frame::at(
                13,
                "<module>",
                r#"    print("name=full-round-" + context["candidate"] + "-" + context["base"], file=output)"#,
                "",
            )],
            PrintDigest => vec![Frame::at(
                14,
                "<module>",
                r#"print("Context SHA-256", hashlib.sha256(raw).hexdigest())"#,
                "",
            )],
        }
    }
}

impl ArchiveFailure {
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
        let mut positions = false;
        if minor >= 11 {
            let code = py.import("builtins")?.getattr("compile")?.call1((
                "value[0]",
                "<archive location>",
                "eval",
            ))?;
            for row in code.call_method0("co_positions")?.try_iter()? {
                if !row?.get_item(2)?.is_none() {
                    positions = true;
                    break;
                }
            }
        }
        let module_filename = py.import("os")?.call_method1("fsdecode", (entry,))?;
        let decisions = entry.with_file_name("host_decisions.py");
        let decisions_filename = py.import("os")?.call_method1("fsdecode", (decisions,))?;
        let frames = PyList::empty(py);
        for mut frame in self.site.frames() {
            // CPython 3.14 locates a failing context-manager exit at its
            // manager expression. Older interpreters locate the whole with block.
            if minor >= 14 && matches!(self.site, Site::CloseOutput) {
                frame.expression = r#"open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8")"#;
            }
            let filename = if frame.function == "<module>" {
                &module_filename
            } else {
                &decisions_filename
            };
            let kwargs = PyDict::new(py);
            kwargs.set_item("lookup_line", false)?;
            kwargs.set_item("line", format!("{}\n", frame.source))?;
            if positions && !frame.expression.is_empty() {
                let start = frame
                    .source
                    .find(frame.expression)
                    .expect("diagnostic expression is part of its source line");
                kwargs.set_item("end_lineno", frame.line)?;
                kwargs.set_item("colno", start)?;
                kwargs.set_item("end_colno", start + frame.expression.len())?;
            }
            frames.append(
                traceback
                    .getattr("FrameSummary")?
                    .call((filename, frame.line, frame.function), Some(&kwargs))?,
            )?;
        }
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
