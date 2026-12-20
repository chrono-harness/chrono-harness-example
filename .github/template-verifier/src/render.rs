use super::{Host, MANIFEST, file, policy};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PySet};

const FILES: &[&str] = &[
    ".chrono-harness/install-tools.sh",
    ".chrono-harness/installer/fetch.sh",
    ".chrono-harness/installer/request.json",
    ".config/mise/conf.d/.gitignore",
    ".config/mise/conf.d/selected-chrono-harness.toml",
    ".github/dependabot.yml",
    ".github/workflows/dependabot-auto-merge.yml",
    ".github/roadmap.cjs",
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/PULL_REQUEST_TEMPLATE.zh-CN.md",
    ".github/ISSUE_TEMPLATE/bug.yml",
    ".github/ISSUE_TEMPLATE/bug.zh-CN.yml",
    ".github/ISSUE_TEMPLATE/documentation.yml",
    ".github/ISSUE_TEMPLATE/documentation.zh-CN.yml",
    ".github/ISSUE_TEMPLATE/enhancement.yml",
    ".github/ISSUE_TEMPLATE/enhancement.zh-CN.yml",
    ".github/ISSUE_TEMPLATE/question.yml",
    ".github/ISSUE_TEMPLATE/question.zh-CN.yml",
    "docs/licenses/methodology-attribution.md",
    "docs/licenses/methodology-attribution.zh-CN.md",
    "docs/licenses/trureturing-Apache-2.0.txt",
];
const ROADMAP: &str = ".github/workflows/issue-roadmap.yml";

impl<'py> Host<'py> {
    // verus-boundary 3c3ab5846d5872f8629bbe2bce389f8597c96322ab729f93390d7091880fd068 Bind YAML, subprocess output and Copier data to tag_pair, include, each and verify_render.
    pub(super) fn verify(&self) -> PyResult<()> {
        let host = self.get("Path")?.call_method0("cwd")?;
        let answers = self.get("yaml")?.call_method1(
            "safe_load",
            (file(&host, ".chrono-harness/template-answers.yml")?.call_method0("read_text")?,),
        )?;
        let source = answers.get_item("_src_path")?;
        let tag = answers.get_item("_commit")?;
        let error = "expected a tagged chrono-harness template release";
        self.require("source", &source, error, None)?;
        self.require("tag", &tag, error, None)?;
        let remote = format!(
            "https://github.com/{}.git",
            source.call_method1("removeprefix", ("gh:",))?
        );
        let reference = format!("refs/tags/{tag}");
        let git = PyList::new(
            self.py,
            [
                "git",
                "ls-remote",
                "--exit-code",
                remote.as_str(),
                reference.as_str(),
            ],
        )?;
        let kwargs = PyDict::new(self.py);
        kwargs.set_item("text", true)?;
        let output = self
            .get("subprocess")?
            .call_method("check_output", (git,), Some(&kwargs))?
            .call_method0("split")?;
        let tokens = output.cast::<PyList>()?;
        policy::tag_pair(
            tokens.len(),
            |n| {
                pyo3::exceptions::PyValueError::new_err(format!(
                    "not enough values to unpack (expected 2, got {n})"
                ))
            },
            || pyo3::exceptions::PyValueError::new_err("too many values to unpack (expected 2)"),
        )?;
        let commit = tokens.get_item(0)?;
        let error = "cannot resolve the selected template tag";
        self.require(
            "ref",
            &tokens.get_item(1)?,
            error,
            Some(&reference.into_pyobject(self.py)?.into_any()),
        )?;
        self.require("commit", &commit, error, None)?;
        let data = PyDict::new(self.py);
        answers
            .call_method0("items")?
            .try_iter()?
            .try_for_each(|row| {
                let row = row?;
                let key = row.get_item(0)?;
                policy::include(
                    !key.call_method1("startswith", ("_",))?.is_truthy()?,
                    || data.set_item(&key, row.get_item(1)?),
                )
            })?;
        let config = self.toml(&file(&host, MANIFEST)?)?;
        let release = config
            .get_item("tools")?
            .get_item("http:chrono-host-release")?;
        let artifact = PyDict::new(self.py);
        artifact.set_item("version", release.get_item("version")?)?;
        policy::each(
            &[
                ("linux_sha256", "linux-x64"),
                ("macos_sha256", "macos-arm64"),
            ],
            |(key, platform)| {
                artifact.set_item(
                    key,
                    release
                        .get_item("platforms")?
                        .get_item(platform)?
                        .get_item("checksum")?
                        .call_method1("removeprefix", ("sha256:",))?,
                )
            },
        )?;
        data.set_item("host_release_artifact", artifact)?;
        let args = PyDict::new(self.py);
        args.set_item("vcs_ref", &commit)?;
        args.set_item("data", data)?;
        args.set_item("defaults", true)?;
        args.set_item("quiet", true)?;
        self.get("run_copy")?
            .call((&source, &self.rendered), Some(&args))?;
        self.print(format!(
            "Rendered {source}@{tag} from {commit} for {}",
            answers.get_item("repository")?
        ))?;
        policy::verify_render(
            || self.check_files(&host),
            || self.check_configuration(&host, &config, &answers),
        )
    }

    // verus-boundary cc58fa76b9124d21e90857335cbd23210229e0c3d2a79c034b22aaa32a9c75ab Supply each with file bytes, guide symlink observations and the normalized workflow.
    fn check_files(&self, host: &Bound<'py, PyAny>) -> PyResult<()> {
        let os = self.get("os")?;
        let rendered = os.call_method1("readlink", (file(&self.rendered, "AGENTS.md")?,))?;
        let guide = os.call_method1("readlink", (file(host, "AGENTS.md")?,))?;
        let error = "the example has lost its adopted agent guide";
        self.require("guide-pair", &rendered, error, Some(&guide))?;
        self.require("guide", &guide, error, None)?;
        policy::each(FILES, |path| {
            let expected = file(&self.rendered, path)?.call_method0("read_bytes")?;
            let observed = file(host, path)?.call_method0("read_bytes")?;
            self.require(
                "file",
                &expected,
                &format!("installed template file differs: {path}"),
                Some(&observed),
            )
        })?;
        let normalized = self.get("normalize_release_verifier")?;
        let expected =
            normalized.call1((file(&self.rendered, ROADMAP)?.call_method0("read_bytes")?,))?;
        let observed = normalized.call1((file(host, ROADMAP)?.call_method0("read_bytes")?,))?;
        self.require(
            "file",
            &expected,
            &format!("installed template file differs: {ROADMAP}"),
            Some(&observed),
        )
    }

    // verus-boundary 3e4a818daa27b400190fe67a003120efd139a5fc6210ee0288c8ace1a6b22592 Pass Python TOML, task, tool and usage observations to each and require.
    fn check_configuration(
        &self,
        host: &Bound<'py, PyAny>,
        config: &Bound<'py, PyAny>,
        answers: &Bound<'py, PyAny>,
    ) -> PyResult<()> {
        let rendered = self.toml(&file(&self.rendered, MANIFEST)?)?;
        self.require(
            "local-retention",
            &answers.call_method1("get", ("local_check_retention",))?,
            "the example uses its registered worktree maintenance",
            None,
        )?;
        self.require(
            "native-retention",
            &answers.call_method1("get", ("native_check_keep_seconds",))?,
            "the Python example does not produce native compilation directories",
            None,
        )?;
        policy::each(&[host, &self.rendered], |root| {
            let exists =
                file(root, ".chrono-harness/maintain-checks.json")?.call_method0("exists")?;
            self.require(
                "standalone-retention",
                &exists,
                "unexpected standalone retention request in the example",
                None,
            )?;
            let tasks = self.toml(&file(root, MANIFEST)?)?.get_item("tasks")?;
            self.require(
                "second-maintenance",
                &PyBool::new(self.py, tasks.contains("harness-maintain-checks")?)
                    .to_owned()
                    .into_any(),
                "unexpected second maintenance task in the example",
                None,
            )
        })?;
        let setup = |v: &Bound<'py, PyAny>| {
            v.get_item("tasks")?
                .get_item("harness-setup")?
                .get_item("run")
        };
        let mut expected = setup(&rendered)?.extract::<Vec<String>>()?;
        expected.push("sh .chrono-harness/setup-maintenance.sh".to_owned());
        let expected = PyList::new(self.py, expected)?.into_any();
        self.require(
            "setup",
            &setup(config)?,
            "host setup must run the rendered installer followed by maintenance setup",
            Some(&expected),
        )?;
        self.require(
            "auto-install",
            &config
                .get_item("settings")?
                .get_item("task")?
                .get_item("run_auto_install")?,
            "setup must resolve tools before mise installs them",
            None,
        )?;
        let selected = rendered.get_item("tools")?;
        let installed = config.get_item("tools")?;
        let set = self.py.get_type::<PySet>();
        self.require(
            "tools",
            &set.call1((&installed,))?,
            "installed tools differ from the host's Copier selection",
            Some(&set.call1((&selected,))?),
        )?;
        selected.try_iter()?.try_for_each(|name| {
            let name = name?;
            let bin =
                |v: &Bound<'py, PyAny>| v.get_item(&name)?.call_method1("get", ("bin", &name));
            self.require(
                "executable",
                &bin(&installed)?,
                &format!("different installed executable for {name}"),
                Some(&bin(&selected)?),
            )
        })?;
        policy::each(
            &[
                (
                    ".chrono-harness/USAGE.md",
                    "This repository is a Python example",
                ),
                (".chrono-harness/USAGE.zh-CN.md", "本仓是 Python 业务示例"),
            ],
            |(path, message)| {
                let usage = file(host, path)?.call_method0("read_text")?;
                self.require(
                    "usage",
                    &PyBool::new(self.py, usage.contains(message)?)
                        .to_owned()
                        .into_any(),
                    &format!("missing local example instructions in {path}"),
                    None,
                )
            },
        )?;
        Ok(())
    }
}
