use super::{Host, MANIFEST, file, policy};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString};

impl<'py> Host<'py> {
    fn run(
        &self,
        command: &[&str],
        env: &Bound<'py, PyDict>,
        capture: bool,
        check: bool,
        input: Option<&str>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let options = PyDict::new(self.py);
        options.set_item("cwd", &self.rendered)?;
        options.set_item("env", env)?;
        if capture {
            options.set_item("capture_output", true)?;
            options.set_item("text", true)?;
        }
        if check {
            options.set_item("check", true)?;
        }
        if let Some(data) = input {
            options.set_item("input", data)?;
        }
        self.get("subprocess")?.call_method(
            "run",
            (PyList::new(self.py, command)?,),
            Some(&options),
        )
    }

    fn selected_version(
        &self,
        receipt: &Bound<'py, PyAny>,
        names: &str,
        message: &str,
    ) -> PyResult<Bound<'py, PyAny>> {
        let keys = self
            .py
            .import("builtins")?
            .call_method1("sorted", (receipt,))?;
        self.require(names, &keys, message, None)?;
        receipt.get_item("chrono-diagnostics")?.get_item(0)
    }

    pub(super) fn install_diagnostics(&self) -> PyResult<()> {
        let recipe = file(&self.rendered, MANIFEST)?;
        self.get("shutil")?
            .call_method1("copyfile", (MANIFEST, &recipe))?;
        let tools = self.toml(&recipe)?.get_item("tools")?;
        let name = "http:chrono-diagnostics";
        let version = tools.get_item(name)?.get_item("version")?;
        let other = PyList::empty(self.py);
        for item in tools.try_iter()? {
            let item = item?;
            if item.ne(name)? {
                other.append(item)?;
            }
        }
        let env = PyDict::new(self.py);
        env.call_method1("update", (self.get("os")?.getattr("environ")?,))?;
        env.set_item(
            "MISE_DISABLE_TOOLS",
            PyString::new(self.py, ",").call_method1("join", (other,))?,
        )?;
        env.set_item("MISE_TRUSTED_CONFIG_PATHS", self.rendered.str()?)?;
        env.call_method1("pop", ("CHRONO_TOOL_CHANNEL", self.py.None()))?;

        let receipt = file(
            &self.rendered,
            ".chrono-harness/state/tool-selection/versions.toml",
        )?;
        let mut test = Installation {
            host: self,
            recipe,
            tools,
            version,
            env,
            receipt,
            fixed: None,
            bad_env: None,
            stable: None,
        };
        super::driver::verify_installation(&mut test)
    }
}

struct Installation<'a, 'py> {
    host: &'a Host<'py>,
    recipe: Bound<'py, PyAny>,
    tools: Bound<'py, PyAny>,
    version: Bound<'py, PyAny>,
    env: Bound<'py, PyDict>,
    receipt: Bound<'py, PyAny>,
    fixed: Option<Bound<'py, PyAny>>,
    bad_env: Option<Bound<'py, PyDict>>,
    stable: Option<Bound<'py, PyAny>>,
}

impl super::driver::Installation for Installation<'_, '_> {
    type Error = PyErr;
    fn attempt(&mut self, stage: super::driver::Stage) -> PyResult<()> {
        use super::driver::Stage;
        let h = self.host;
        let install = ["sh", ".chrono-harness/install-tools.sh"];
        match stage {
            Stage::Fixed => {
                let fixed_env = self.env.copy()?;
                fixed_env.set_item("CHRONO_CI_FIXED_PINS", self.recipe.str()?)?;
                h.run(&install, &fixed_env, false, true, None)?;
                let fixed = self.receipt.call_method0("read_bytes")?;
                let selected = h
                    .get("tomllib")?
                    .call_method1("loads", (fixed.call_method0("decode")?,))?;
                let fixed_version = h.selected_version(
                    &selected,
                    "exact-names",
                    "the fixed recipe installed unexpected tools",
                )?;
                h.require(
                    "exact-version",
                    &fixed_version,
                    "the installer did not use the fixed diagnostics recipe",
                    Some(&self.version),
                )?;

                self.fixed = Some(fixed);
            }
            Stage::Rejected => {
                let bad_recipe = file(&h.rendered, "invalid-checksums.toml")?;
                let mut invalid = self.recipe.call_method0("read_text")?;
                let invalid_checksum = format!("sha256:{}", "0".repeat(64));
                for platform in self
                    .tools
                    .get_item("http:chrono-diagnostics")?
                    .get_item("platforms")?
                    .call_method0("values")?
                    .try_iter()?
                {
                    invalid = invalid.call_method1(
                        "replace",
                        (platform?.get_item("checksum")?, &invalid_checksum),
                    )?;
                }
                bad_recipe.call_method1("write_text", (invalid,))?;
                let bad_env = self.env.copy()?;
                bad_env.set_item("CHRONO_CI_FIXED_PINS", bad_recipe.str()?)?;
                let rejected = h.run(&install, &bad_env, true, false, None)?;
                let status = rejected.getattr("returncode")?.extract::<i64>()?;
                let matched = status != 0
                    && rejected
                        .getattr("stderr")?
                        .contains("SHA-256 mismatch for ")?;
                if !policy::checksum_rejected(status, matched) {
                    return Err(PyValueError::new_err(format!(
                        "expected a diagnostics checksum mismatch, got {status}: {}",
                        rejected.getattr("stderr")?
                    )));
                }
                h.require(
                    "file",
                    &self.receipt.call_method0("read_bytes")?,
                    "a rejected recipe changed the tool selection",
                    self.fixed.as_ref(),
                )?;
                self.bad_env = Some(bad_env);
            }
            Stage::Exact => {
                let bad_env = self
                    .bad_env
                    .as_ref()
                    .expect("rejected installation supplies its environment");
                let version = &self.version;
                bad_env.set_item("CHRONO_TOOL_CHANNEL", format!("v{version}"))?;
                h.run(&install, &bad_env, false, true, None)?;
                let observed = h.toml(&self.receipt)?;
                let error = "the exact override did not resolve the selected diagnostics release";
                let exact = h.selected_version(&observed, "exact-names", error)?;
                h.require("exact-version", &exact, error, Some(&self.version))?;
            }
            Stage::Trace => {
                let trace = h.run(
                    &[
                        "mise",
                        "exec",
                        "--",
                        "chrono-diagnostics",
                        "trace-events-v1",
                        "--sink-only",
                        "example",
                    ],
                    &self.env,
                    true,
                    true,
                    Some("\"finish\"\n\"ok\"\n"),
                )?;
                h.require(
                    "trace",
                    &trace.getattr("stdout")?.call_method0("splitlines")?,
                    "the installed diagnostics did not deliver its terminal reply",
                    None,
                )?;
            }
            Stage::Stable => {
                h.run(&install, &self.env, false, true, None)?;
                let selected = h.toml(&self.receipt)?;
                let stable = h.selected_version(
                    &selected,
                    "stable-names",
                    "the repository's tool choice was not preserved",
                )?;
                h.require(
                    "stable-version",
                    &stable,
                    "expected a stable diagnostics release from the repository policy",
                    None,
                )?;
                self.stable = Some(stable);
            }
            Stage::Version => {
                let stable = self
                    .stable
                    .as_ref()
                    .expect("stable installation supplies its version");
                let version = &self.version;
                let checked = h.run(
                    &["mise", "exec", "--", "chrono-diagnostics", "--version"],
                    &self.env,
                    true,
                    true,
                    None,
                )?;
                let expected = format!("chrono-diagnostics {stable}").into_pyobject(h.py)?;
                h.require(
                    "checked-version",
                    &checked.getattr("stdout")?.call_method0("strip")?,
                    "the installed diagnostics did not report the resolved stable version",
                    Some(expected.as_any()),
                )?;
                h.print(format!("Exercised exact diagnostics v{version}, then installed repository-selected stable v{stable}"))?;
            }
        }
        Ok(())
    }
}
