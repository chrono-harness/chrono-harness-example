use super::{Fixture, check, diagnostic, order, status_is};
use pyo3::prelude::*;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::{ffi::OsStr, fs, io, path::PathBuf, process::Output};

// These are the fixed components supplied by the example workflow.
const FIXED: &[(&str, &str)] = &[
    ("PR", "chrono-pr"),
    ("", "chrono-ci"),
    ("DIAGNOSTICS", "chrono-diagnostics"),
    ("DISTRIBUTION", "chrono-distribution"),
    ("RUNNER", "chrono-harness"),
    ("JUDGE_CI", "chrono-judge-ci"),
    ("JUDGE_FILEMAP", "chrono-judge-filemap"),
    ("JUDGE_PROJECTS", "chrono-judge-projects"),
    ("JUDGE_REGISTRATION", "chrono-judge-registration"),
    ("JUDGE_ROUTES", "chrono-judge-routes"),
    ("WORKTREE", "chrono-worktree"),
];
const URL: &str =
    "https://github.com/chrono-harness/tool/releases/download/v1.0.0/tool-linux-x86_64";

struct Scope {
    f: Fixture,
    recipe_copy: PathBuf,
    fixed: Vec<(String, PathBuf)>,
}

impl Scope {
    // verus-boundary 9dc8a0459d89cc38324b875c85c4729784a05bbde70f109067e3db448f302516 Bind recipe removal and command environment to clear_recipe and environment.
    fn run(
        &self,
        job: Option<&str>,
        args: &[&str],
        overrides: &[(&str, &OsStr)],
    ) -> PyResult<Output> {
        fs::write(&self.f.log, [])?;
        order::clear_recipe(fs::remove_file(&self.recipe_copy), |error| {
            error.kind() == io::ErrorKind::NotFound
        })?;
        let mut vars = order::environment(
            job,
            |job| {
                let mut vars = vec![
                    ("GITHUB_ACTIONS", OsStr::new("true")),
                    ("GITHUB_JOB", job.as_ref()),
                    ("RUNNER_TEMP", self.f.root.as_os_str()),
                ];
                vars.extend(self.fixed.iter().map(|(k, p)| (k.as_str(), p.as_os_str())));
                vars
            },
            Vec::new,
        );
        vars.extend_from_slice(overrides);
        self.f.install(args, &vars)
    }

    // verus-boundary 7fe33bb0f1a1af5b761b23a662e70a99eae70d5dd2d2c1f773cbdacf734ca043 Parse the mise log and pass command observations to batch_index and installation_order.
    fn calls(&self, rust: bool) -> PyResult<Vec<String>> {
        let text = fs::read_to_string(&self.f.log)?;
        let rows: Vec<_> = text
            .lines()
            .map(|s| s.split_whitespace().collect::<Vec<_>>())
            .collect();
        let batch = rows
            .get(order::batch_index(rust))
            .cloned()
            .unwrap_or_default();
        check(
            order::installation_order(
                rust,
                rows.len(),
                rows.first().map(Vec::as_slice) == Some(&["rust"][..]),
                batch.contains(&"http:verus"),
            ),
            format!("unexpected install order: {rows:?}"),
        )?;
        Ok(batch.into_iter().map(str::to_owned).collect())
    }
}

#[pyfunction]
// verus-boundary dbefa68a193371c66775ea1b6627232d2f63641bdf5a621cfffbc665aa289399 Provide Unix links, inode, staged bytes and process observations for scope_checks, each and staged_recipe.
pub(super) fn rust_scope(installer: PathBuf, entry: PathBuf) -> PyResult<()> {
    let mut f = Fixture::new(installer, &entry, &["dirname", "mise", "ln"])?;
    let bins = f.checkout.join(".chrono-harness/bin");
    let outside = f.root.join("tools");
    fs::create_dir_all(&bins)?;
    fs::create_dir(&outside)?;
    let pin = f.checkout.join(".config/mise/conf.d/chrono-harness.toml");
    fs::create_dir_all(pin.parent().unwrap())?;
    let checksum = format!("sha256:{}", "a".repeat(64));
    let recipe = format!("linux-x64 = {{ url = \"{URL}\", checksum = \"{checksum}\" }}\n");
    fs::write(&pin, &recipe)?;
    let recipe_copy = f.root.join("used-recipe");
    f.set("CHRONO_EXAMPLE_INSTALL_ROOT", outside.as_os_str());
    f.set("INSTALL_RECIPE", recipe_copy.as_os_str());
    let fixed = FIXED
        .iter()
        .map(|&(key, name)| {
            let path = f.root.join(format!("chrono-component.{name}")).join(name);
            fs::create_dir(path.parent().unwrap())?;
            fs::write(&path, [])?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            let variable = order::observe(
                key.is_empty(),
                || "CHRONO_CI_EXECUTABLE".to_owned(),
                || format!("CHRONO_CI_{key}_EXECUTABLE"),
            );
            Ok((variable, path))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let scope = Scope {
        f,
        recipe_copy,
        fixed,
    };
    let link = bins.join("verus");
    fs::create_dir(&link)?;
    let target = outside.join("verus");
    let invalid_ci = &scope.fixed[0].1;
    let invalid = [
        (
            "detect",
            "CHRONO_CI_PR_EXECUTABLE",
            OsStr::new(""),
            "missing fixed chrono-pr",
        ),
        (
            "unit_harness",
            "CHRONO_CI_EXECUTABLE",
            OsStr::new(""),
            "missing fixed chrono-ci",
        ),
        (
            "detect",
            "CHRONO_CI_EXECUTABLE",
            invalid_ci.as_os_str(),
            "Invalid verified chrono-ci path",
        ),
    ];
    order::scope_checks(
        || {
            order::each(invalid.len(), |i| {
                let (job, key, path, msg) = invalid[i];
                let out = scope.run(Some(job), &[], &[(key, path)])?;
                check(!out.status.success(), "accepted an invalid fixed tool")?;
                diagnostic(&out, msg)?;
                check(
                    fs::read(&scope.f.log)?.is_empty(),
                    "started mise before validating fixed tools",
                )
            })
        },
        || {
            let occupied = scope.run(Some("detect"), &[], &[])?;
            status_is(&occupied, 1)?;
            diagnostic(&occupied, "already exists")?;
            check(
                fs::read_dir(&link)?.next().is_none(),
                "changed the occupied directory",
            )?;
            scope.calls(false)?;
            fs::remove_dir(&link)?;
            Ok(())
        },
        || {
            let hosted = scope.run(Some("unit_harness"), &[], &[])?;
            status_is(&hosted, 0)?;
            let calls = scope.calls(false)?;
            order::each(scope.fixed.len(), |i| {
                let (_, path) = &scope.fixed[i];
                let name = path.file_name().unwrap();
                check(
                    fs::read_link(bins.join(name))? == *path,
                    format!("wrong link: {name:?}"),
                )?;
                check(
                    !calls.contains(&format!("http:{}", name.to_string_lossy())),
                    format!("reinstalled the fixed tool {name:?}"),
                )
            })?;
            let copy = fs::read_to_string(&scope.recipe_copy)?;
            let id = copy
                .split_once(&format!("{URL}?request=example-mise."))
                .and_then(|(_, rest)| rest.chars().next());
            check(
                order::staged_recipe(
                    copy.contains(&checksum),
                    id == Some('_'),
                    id.is_some_and(char::is_alphanumeric),
                ),
                "incorrect staged release recipe",
            )?;
            check(
                fs::read_to_string(&pin)? == recipe,
                "modified the checkout recipe",
            )?;
            check(!scope.f.staged()?, "retained the temporary stage")?;
            check(fs::read_link(&link)? == target, "wrong verus target")?;
            Ok(fs::symlink_metadata(&link)?.ino())
        },
        |inode| {
            let flags = ["--with-rust", "--with-rust=true"];
            order::each(flags.len(), |i| {
                let arg = flags[i];
                let out = scope.run(Some("different_name"), &[arg], &[])?;
                status_is(&out, 0)?;
                check(
                    fs::symlink_metadata(&link)?.ino() == inode,
                    "replaced an unchanged link",
                )?;
                scope.calls(true).map(|_| ())
            })?;
            let disabled = scope.run(Some(""), &["--with-rust=false"], &[])?;
            status_is(&disabled, 0)?;
            scope.calls(false).map(|_| ())
        },
        || {
            fs::remove_file(&link)?;
            symlink(scope.f.root.join("old"), &link)?;
            let local = scope.run(None, &[], &[])?;
            status_is(&local, 0)?;
            check(
                fs::read_link(&link)? == target,
                "did not replace stale link",
            )?;
            let calls = scope.calls(true)?;
            let required = ["http:chrono-ci", "http:chrono-pr"];
            order::each(required.len(), |i| {
                let tool = required[i];
                check(
                    calls.iter().any(|t| t == tool),
                    format!("local batch missing {tool}"),
                )
            })?;
            check(
                fs::read_link(bins.join("chrono-ci"))? == outside.join("chrono-ci"),
                "wrong local ci link",
            )?;
            check(!scope.recipe_copy.exists(), "staged the local recipe")
        },
        || {
            fs::remove_file(&link)?;
            fs::write(&link, "existing file")?;
            let existing = scope.run(Some("aggregate"), &[], &[])?;
            status_is(&existing, 1)?;
            check(
                fs::read_to_string(&link)? == "existing file",
                "overwrote the existing file",
            )?;
            scope.calls(false).map(|_| ())
        },
    )
}
