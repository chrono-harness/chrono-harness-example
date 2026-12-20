#![allow(unexpected_cfgs)]

mod driver;
mod policy;
mod process;

use driver::Stage as Check;
use policy::{Platform, check, document, substitution};
use process::{Reply, Result, location, observe, required, run};
use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, Write},
    os::unix::{ffi::OsStringExt, fs::MetadataExt},
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
};

const MERGED: &str = r#"
    first(.[] | select(.base.ref == "dev" and .merge_commit_sha == $commit and .merged_at != null))
    | [.number,.head.sha,.merge_commit_sha] | @tsv"#;
const LAST_PULL: &str =
    "[.[] | select(.merged_at != null)][0] | [.number,.head.sha,.merge_commit_sha] | @tsv";
const PULL: &str = r#".schema == "chrono-pr-result/v3" and .pr == $number and .pr_state == "MERGED"
   and .observed_head == $expected and .merge_commit == $landed and .command_exit_code == 0"#;
const STALE: &str = r#"
  .pr == $number and .expected_head == $expected and .observed_head == $observed
  and .outcome == "stale" and .command_exit_code == 4"#;
const RUN: &str = r#"
      .schema == "chrono-run-result/v1" and .outcome == "passed" and
      .run.databaseId == $id and .run.headSha == $sha and .run.event == $event and
      .run.status == "completed" and .run.conclusion == "success" and (.run.jobs | length > 0)"#;
const REMINDERS: &str =
    r#".schema == "chrono-pr-reminders/v1" and (.pull_requests | type == "array")"#;
const CONTEXTS: &str = r#"
    .data.repository.object as $commit
    | select($commit != null)
    | {oid: $commit.oid, contexts: [
        $commit.statusCheckRollup.contexts.nodes[]?
        | {type: .__typename, name: (.name // .context), state: (.status // .state),
           conclusion, id: .databaseId, suite: .checkSuite.databaseId,
           workflow: .checkSuite.workflowRun.workflow.databaseId,
           latest: [.checkSuite.checkRuns.nodes[]?.databaseId]}
      ]}"#;
const DATABASE: &[u8] = b"CREATE TABLE reminder(
  repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
  expires INTEGER NOT NULL, PRIMARY KEY(repository,number)
) WITHOUT ROWID;
INSERT INTO reminder VALUES ('example/host', 1, 'expired', unixepoch() - 1);
INSERT INTO reminder VALUES ('example/host', 2, 'boundary', unixepoch());
INSERT INTO reminder VALUES ('example/host', 3, 'live', unixepoch() + 86400);
";

fn captured(entry: &OsStr, line: u32, cmd: &mut Command) -> Result<OsString> {
    let reply = observe(entry, line, cmd, None)?;
    check(reply.status)?;
    Ok(OsString::from_vec(substitution(reply.stdout)))
}

fn write_output(bytes: &[u8], stderr: bool) -> Result<()> {
    if stderr {
        io::stderr().write_all(bytes)
    } else {
        io::stdout().write_all(bytes)
    }
    .map_err(|_| 1)
}

fn filter(entry: &OsStr, line: u32, args: &[&str], data: &[u8], stderr: bool) -> Result<()> {
    let reply = observe(entry, line, Command::new("jq").args(args), Some(data))?;
    write_output(&reply.stdout, stderr)?;
    check(reply.status)
}

fn pipe(
    entry: &OsStr,
    line: u32,
    producer: &mut Command,
    line2: u32,
    jq: &mut Command,
) -> Result<Reply> {
    let first = producer
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map(|mut child| {
            let pipe = child.stdout.take().expect("piped producer stdout");
            (child, Stdio::from(pipe))
        })
        .map_err(|error| process::launch_error(entry, producer, line, error));
    process::connect(
        first,
        Stdio::null(),
        |input| {
            let mut next = Command::new(jq.get_program());
            next.args(jq.get_args())
                .stdin(input)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit());
            let second = next.spawn();
            // Close the parent's copy of the pipe before joining either side.
            drop(next);
            let output = second
                .and_then(|child| child.wait_with_output())
                .map_err(|error| process::launch_error(entry, jq, line2, error))?;
            Ok(Reply {
                status: process::code(output.status),
                stdout: output.stdout,
            })
        },
        |mut child| {
            child
                .wait()
                .map(process::code)
                .map_err(|error| process::launch_error(entry, producer, line, error))
        },
    )
}

fn show_pipe(
    entry: &OsStr,
    line: u32,
    producer: &mut Command,
    line2: u32,
    args: &[&str],
) -> Result<()> {
    let reply = pipe(entry, line, producer, line2, Command::new("jq").args(args))?;
    write_output(&reply.stdout, false)?;
    check(reply.status)
}

#[derive(Default)]
struct Adoption {
    entry: OsString,
    args: Vec<OsString>,
    release: OsString,
    version: String,
    platform: &'static str,
    digest: String,
    sha: String,
    commit: String,
    repository: String,
    number: String,
    expected: String,
    fixture: Option<PathBuf>,
}

impl Adoption {
    fn capture(&self, line: u32, cmd: &mut Command) -> Result<String> {
        Ok(captured(&self.entry, line, cmd)?
            .to_string_lossy()
            .into_owned())
    }

    fn comparison_output(&self, line: u32, command: &mut Command) -> String {
        observe(&self.entry, line, command, None)
            .map(|reply| String::from_utf8_lossy(&substitution(reply.stdout)).into_owned())
            .unwrap_or_default()
    }

    fn variable(&self, name: &str, line: u32) -> Result<String> {
        Ok(required(&self.entry, name, line)?
            .to_string_lossy()
            .into_owned())
    }

    fn release(&mut self) -> Result<()> {
        let default = OsStr::new(".config/mise/conf.d/chrono-harness.toml");
        let pin = self
            .args
            .first()
            .filter(|p| !p.is_empty())
            .map(OsString::as_os_str)
            .unwrap_or(default);
        self.release = if self.args.is_empty() {
            captured(
                &self.entry,
                5,
                Command::new("mise").args(["which", "chrono-pr"]),
            )?
        } else {
            self.args
                .get(1)
                .filter(|p| !p.is_empty())
                .cloned()
                .ok_or_else(|| {
                    location(
                        &self.entry,
                        7,
                        "2: provide the installed component executable",
                    );
                    1
                })?
        };
        let os = self.variable("RUNNER_OS", 9)?;
        let arch = self.variable("RUNNER_ARCH", 9)?;
        self.platform =
            match policy::platform(os == "Linux", os == "macOS", arch == "X64", arch == "ARM64") {
                Platform::Linux => "linux-x64",
                Platform::Mac => "macos-arm64",
                Platform::Unsupported => {
                    eprintln!("Unsupported chrono-pr platform {os}/{arch}");
                    return Err(1);
                }
            };
        let config = |line, key: &str| {
            self.capture(
                line,
                Command::new("mise")
                    .args(["config", "get", "--file"])
                    .arg(pin)
                    .arg(format!("tools.\"http:chrono-pr\".{key}")),
            )
        };
        let version = config(15, "version")?;
        let checksum = config(16, &format!("platforms.{}.checksum", self.platform))?;
        self.version = version;
        let file = process::read_input(&self.entry, 17, &self.release)?;
        let digest = self.capture(17, Command::new("shasum").args(["-a", "256"]).stdin(file))?;
        self.digest = format!("sha256:{}", digest.split(' ').next().unwrap_or(""));
        if !policy::digest_matches(self.digest.as_bytes(), checksum.as_bytes()) {
            eprintln!(
                "chrono-pr {} for {} has {}, expected {}",
                self.version, self.platform, self.digest, checksum
            );
            return Err(1);
        }
        Ok(())
    }

    fn candidate(&mut self) -> Result<()> {
        let head = self.comparison_output(22, Command::new("git").args(["rev-parse", "HEAD"]));
        self.sha = self.variable("GITHUB_SHA", 22)?;
        if head != self.sha {
            return Err(1);
        }
        self.commit = self.sha.clone();
        if self.variable("GITHUB_EVENT_NAME", 24)? == "pull_request" {
            let file = required(&self.entry, "GITHUB_EVENT_PATH", 25)?;
            let row = self.capture(
                25,
                Command::new("jq")
                    .args(["-er", "[.number, .pull_request.head.sha] | @tsv"])
                    .arg(file),
            )?;
            let mut fields = row
                .split('\n')
                .next()
                .unwrap_or("")
                .split_ascii_whitespace();
            let number = fields.next().unwrap_or("");
            let head = fields.collect::<Vec<_>>().join(" ");
            self.commit = self.capture(27, Command::new("git").args(["rev-parse", "HEAD^1"]))?;
            let next =
                self.comparison_output(28, Command::new("git").args(["rev-parse", "HEAD^2"]));
            if next != head {
                return Err(1);
            }
            println!(
                "Verified candidate {} for PR #{number} at head {head}",
                self.sha
            );
        }
        println!(
            "Verified chrono-pr v{} for {} at {} with {}",
            self.version, self.platform, self.sha, self.digest
        );
        Ok(())
    }

    fn diagnostics(&self, result: &[u8]) -> Result<()> {
        filter(
            &self.entry,
            49,
            &["{pr, pr_state, expected_head, observed_head, merge_commit, outcome, error, checks}"],
            result,
            true,
        )?;
        let mut replies = Vec::new();
        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(result) {
            if let Some(receipts) = value["receipts"].as_array() {
                for receipt in receipts {
                    let Some(bytes) = receipt["stdout_bytes"].as_array().and_then(|arr| {
                        arr.iter()
                            .map(|v| u8::try_from(v.as_u64()?).ok())
                            .collect::<Option<Vec<_>>>()
                    }) else {
                        continue;
                    };
                    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                        serde_json::to_writer(&mut replies, &json).expect("write into memory");
                        replies.push(b'\n');
                    }
                }
            } else {
                eprintln!(
                    "Traceback (most recent call last):\n  File \"<string>\", line 3, in <module>\nKeyError: 'receipts'"
                );
            }
        }
        let _ = filter(&self.entry, 59, &["-c", CONTEXTS], &replies, true);
        Ok(())
    }

    fn pull(&mut self) -> Result<()> {
        self.repository = self.variable("GITHUB_REPOSITORY", 35)?;
        let route = format!("repos/{}/commits/{}/pulls", self.repository, self.commit);
        let reply = pipe(
            &self.entry,
            35,
            Command::new("gh").args(["api", &route]),
            36,
            Command::new("jq").args(["-r", "--arg", "commit", &self.commit, MERGED]),
        )?;
        check(reply.status)?;
        let mut merged = String::from_utf8_lossy(&substitution(reply.stdout)).into_owned();
        if merged.is_empty() {
            let route = format!("repos/{}/pulls", self.repository);
            merged = self.capture(
                40,
                Command::new("gh").args([
                    "api",
                    "--method",
                    "GET",
                    &route,
                    "-f",
                    "state=closed",
                    "-f",
                    "base=dev",
                    "-f",
                    "sort=updated",
                    "-f",
                    "direction=desc",
                    "-F",
                    "per_page=100",
                    "--jq",
                    LAST_PULL,
                ]),
            )?;
        }
        let mut parts = merged
            .split('\n')
            .next()
            .unwrap_or("")
            .split_ascii_whitespace();
        self.number = parts.next().unwrap_or("").to_owned();
        self.expected = parts.next().unwrap_or("").to_owned();
        let landed = parts.collect::<Vec<_>>().join(" ");
        if !self.number.is_empty() && !self.expected.is_empty() && landed.is_empty() {
            return Err(1);
        }
        println!(
            "Reading PR #{} at {} (merge {landed})",
            self.number, self.expected
        );
        let reply = match observe(
            &self.entry,
            47,
            Command::new(&self.release).args([
                "pr-status",
                "--pr",
                &self.number,
                "--head-sha",
                &self.expected,
            ]),
            None,
        ) {
            Ok(r) => r,
            Err(status) => Reply {
                status,
                stdout: Vec::new(),
            },
        };
        let result = document(reply.stdout);
        if reply.status != 0 {
            self.diagnostics(&result)?;
            return Err(reply.status);
        }
        filter(
            &self.entry,
            71,
            &[
                "-e",
                "--arg",
                "expected",
                &self.expected,
                "--arg",
                "landed",
                &landed,
                "--argjson",
                "number",
                &self.number,
                PULL,
            ],
            &result,
            false,
        )
    }

    fn stale(&self) -> Result<()> {
        let mut chars = self.expected.chars();
        let first = chars.next();
        let other = format!(
            "{}{}",
            char::from(policy::stale_prefix(first == Some('0'))),
            chars.as_str()
        );
        let watch = observe(
            &self.entry,
            81,
            Command::new(&self.release)
                .args(["pr-watch", "--pr", &self.number, "--head-sha", &other])
                .stdin(Stdio::null()),
            None,
        )?;
        if watch.status != 4 {
            return Err(1);
        }
        filter(
            &self.entry,
            83,
            &[
                "-e",
                "--arg",
                "expected",
                &other,
                "--arg",
                "observed",
                &self.expected,
                "--argjson",
                "number",
                &self.number,
                STALE,
            ],
            &document(watch.stdout),
            false,
        )
    }

    fn database(&mut self) -> Result<()> {
        let fixture = PathBuf::from(captured(&self.entry, 88, Command::new("mktemp").arg("-d"))?);
        let harness = fixture.join(".chrono-harness");
        // Keep the mktemp directory open across mkdir to prevent inode reuse.
        let root = std::fs::File::open(&fixture).ok();
        let identity = |m: std::fs::Metadata| (m.dev(), m.ino());
        let created = root.as_ref().and_then(|f| f.metadata().ok()).map(identity);
        let mkdir = run(
            &self.entry,
            93,
            Command::new("mkdir").arg("-p").arg(&harness),
        );
        process::finish_setup(
            mkdir,
            created,
            || {
                std::fs::symlink_metadata(&fixture)
                    .ok()
                    .filter(|m| m.is_dir())
                    .map(identity)
            },
            |_| {
                // A nonempty directory must survive, even if a file just arrived.
                let _ = std::fs::remove_dir(&fixture);
            },
        )?;
        drop(root);
        let database = harness.join("pr-reminders.sqlite3");
        self.fixture = Some(fixture.clone());
        let reply = observe(
            &self.entry,
            96,
            Command::new("sqlite3").arg(&database),
            Some(DATABASE),
        )?;
        write_output(&reply.stdout, false)?;
        check(reply.status)?;
        show_pipe(
            &self.entry,
            105,
            Command::new(&self.release)
                .args(["pr-reminders", "--host-root"])
                .arg(&fixture),
            105,
            &["-e", "[.pull_requests[].pr] == [3]"],
        )?;
        let remaining = self.comparison_output(
            106,
            Command::new("sqlite3")
                .arg(&database)
                .arg("SELECT group_concat(number) FROM reminder"),
        );
        if remaining == "3" { Ok(()) } else { Err(1) }
    }

    fn verify_run(&self, event: &str, filter: &str) -> Result<()> {
        let route = format!(
            "repos/{}/actions/workflows/chrono-ci.yml/runs",
            self.repository
        );
        let row = self.capture(
            111,
            Command::new("gh").args([
                "api",
                "--method",
                "GET",
                &route,
                "-f",
                &format!("event={event}"),
                "-f",
                filter,
                "-f",
                "status=success",
                "-F",
                "per_page=1",
                "--jq",
                ".workflow_runs[0] | [.id,.head_sha] | @tsv",
            ]),
        )?;
        let mut fields = row
            .split('\n')
            .next()
            .unwrap_or("")
            .split_ascii_whitespace();
        let number = fields.next().unwrap_or("");
        let head = fields.collect::<Vec<_>>().join(" ");
        if !number.is_empty() && head.is_empty() {
            return Err(1);
        }
        println!("Reading {event} run {number} at {head}");
        show_pipe(
            &self.entry,
            117,
            Command::new(&self.release)
                .args(["run-watch", "--run", number, "--head-sha", &head])
                .stdin(Stdio::null()),
            118,
            &[
                "-e",
                "--arg",
                "event",
                event,
                "--arg",
                "sha",
                &head,
                "--argjson",
                "id",
                number,
                RUN,
            ],
        )
    }

    fn cleanup(&self) -> Result<()> {
        if let Some(fixture) = &self.fixture {
            let harness = fixture.join(".chrono-harness");
            let database = harness.join("pr-reminders.sqlite3");
            if database.is_file() {
                run(&self.entry, 90, Command::new("unlink").arg(database))?;
            }
            run(
                &self.entry,
                91,
                Command::new("rmdir").arg(harness).arg(fixture),
            )?;
        }
        Ok(())
    }
}

impl driver::Adoption for Adoption {
    fn attempt(&mut self, step: Check) -> Result<()> {
        match step {
            Check::Release => self.release(),
            Check::Candidate => self.candidate(),
            Check::Reminders => show_pipe(
                &self.entry,
                32,
                Command::new(&self.release).arg("pr-reminders"),
                32,
                &["-e", REMINDERS],
            ),
            Check::Pull => self.pull(),
            Check::Stale => self.stale(),
            Check::Database => self.database(),
            Check::PushRun => self.verify_run("push", "branch=dev"),
            Check::PullRun => {
                self.verify_run("pull_request", &format!("head_sha={}", self.expected))
            }
        }
    }
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(entry) = args.next() else {
        return 2.into();
    };
    let mut adoption = Adoption {
        entry,
        args: args.collect(),
        ..Default::default()
    };
    let result = driver::run_checks(&mut adoption);
    let cleanup = adoption.cleanup();
    process::final_status(result, cleanup).into()
}
