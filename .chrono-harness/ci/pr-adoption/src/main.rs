#![allow(unexpected_cfgs)]

mod driver;
mod policy;
mod process;

use policy::{check, document, substitution};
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

// verus-boundary e28ff9f6c9ad20d0093c1057b67c72264c4ca6106330a86472d9aeadb835c3c2 Read process stdout as raw OsString bytes after check and substitution.
fn captured(entry: &OsStr, line: u32, cmd: &mut Command) -> Result<OsString> {
    let reply = observe(entry, line, cmd, None)?;
    check(reply.status)?;
    Ok(OsString::from_vec(substitution(reply.stdout)))
}

// verus-boundary 8c1e9dcd7076301d699d27fa3ba4133891e587632ab2a3569b311b8a74996e34 Send bytes through the stdout or stderr handle selected by process::select.
fn write_output(bytes: &[u8], stderr: bool) -> Result<()> {
    process::select(
        stderr,
        || io::stderr().write_all(bytes),
        || io::stdout().write_all(bytes),
    )
    .map_err(|_| 1)
}

// verus-boundary 7f329baa6c41a50c7b34ec007bab37f4cc5b3694ff1e9673d700e2d8a349abc6 Invoke jq with the supplied stdin, relay stdout and pass its status to check.
fn filter(entry: &OsStr, line: u32, args: &[&str], data: &[u8], stderr: bool) -> Result<()> {
    let reply = observe(entry, line, Command::new("jq").args(args), Some(data))?;
    write_output(&reply.stdout, stderr)?;
    check(reply.status)
}

// verus-boundary 1aa8e9ba5176b845629172bf54f302489780561d6c83434ad5faf73e024f49f5 Bind the OS pipe descriptors and both child waits to process::connect.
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

// verus-boundary 14bef89d3d577237dfc93c8eed9fe9b7048d744881c610a3ec8b1e192d8de44f Render the connected command output and pass its status to check.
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
    // verus-boundary c9248b031a43945483a0d96cb0bd53e66443634869b1bc539d4357bad068c5b6 Decode command bytes with Unix lossy UTF-8 conversion.
    fn capture(&self, line: u32, cmd: &mut Command) -> Result<String> {
        Ok(captured(&self.entry, line, cmd)?
            .to_string_lossy()
            .into_owned())
    }

    // verus-boundary b1ee0aa496439fdf9bee7c081484d7079e351fd8ee4536acd8e053f381333bd9 Read optional comparison bytes with shell substitution and lossy decoding.
    fn comparison_output(&self, line: u32, command: &mut Command) -> String {
        observe(&self.entry, line, command, None)
            .map(|reply| String::from_utf8_lossy(&substitution(reply.stdout)).into_owned())
            .unwrap_or_default()
    }

    // verus-boundary 617a672f0f61a33bbd9930b6aa1c1141ff4cf5b2c2e9e70731cf60780faaa19c Decode the required environment entry supplied by process::required.
    fn variable(&self, name: &str, line: u32) -> Result<String> {
        Ok(required(&self.entry, name, line)?
            .to_string_lossy()
            .into_owned())
    }

    // verus-boundary 767629b603c78ce40efb59fa3385134ac10ced717391c5ac098d4bd3a7b38e08 Bind jq output and serde_json receipt byte decoding to process::receipts.
    fn diagnostics(&self, result: &[u8]) -> Result<()> {
        filter(
            &self.entry,
            49,
            &["{pr, pr_state, expected_head, observed_head, merge_commit, outcome, error, checks}"],
            result,
            true,
        )?;
        let value = serde_json::from_slice::<serde_json::Value>(result).ok();
        let replies = process::receipts(
            value.as_ref().map(|v| v["receipts"].as_array()),
            |rows| {
                let mut replies = Vec::new();
                rows.iter()
                    .filter_map(|receipt| {
                        let bytes = receipt["stdout_bytes"]
                            .as_array()?
                            .iter()
                            .map(|v| u8::try_from(v.as_u64()?).ok())
                            .collect::<Option<Vec<_>>>()?;
                        serde_json::from_slice::<serde_json::Value>(&bytes).ok()
                    })
                    .for_each(|json| {
                        serde_json::to_writer(&mut replies, &json).expect("write into memory");
                        replies.push(b'\n');
                    });
                replies
            },
            || {
                eprintln!(
                    "Traceback (most recent call last):\n  File \"<string>\", line 3, in <module>\nKeyError: 'receipts'"
                )
            },
        );
        let _ = filter(&self.entry, 59, &["-c", CONTEXTS], &replies, true);
        Ok(())
    }

    // verus-boundary d32cca0a4e54a4ecd1ea905eb7482752d8380b0b66020522711c84ee867ed460 Supply gh fields to run_row and bind run-watch output to jq validation.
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
        process::run_row(!number.is_empty(), !head.is_empty())?;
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

    // verus-boundary 10d3c557aebc2ccc1d8eae8e63a666be65ccecb457df5d540996ef5c7dcf64c4 Bind the fixture path and file observations to cleanup and remove_fixture.
    fn cleanup(&self) -> Result<()> {
        process::cleanup(self.fixture.as_ref(), |fixture| {
            let harness = fixture.join(".chrono-harness");
            let database = harness.join("pr-reminders.sqlite3");
            process::remove_fixture(
                database.is_file(),
                || run(&self.entry, 90, Command::new("unlink").arg(database)),
                || {
                    run(
                        &self.entry,
                        91,
                        Command::new("rmdir").arg(harness).arg(fixture),
                    )
                },
            )
        })
    }
}

impl driver::Adoption for Adoption {
    // verus-boundary 01b12519f53ed829241961b610f6c8f2e24a342c9289ba83850a54ff033ded31 Bind mise resolution, platform and checksum observations to release, platform_name and admission.
    fn release(&mut self) -> Result<()> {
        let default = OsStr::new(".config/mise/conf.d/chrono-harness.toml");
        let pin = self
            .args
            .first()
            .filter(|p| !p.is_empty())
            .map(OsString::as_os_str)
            .unwrap_or(default);
        self.release = process::release(
            self.args.is_empty(),
            self.args.get(1).filter(|p| !p.is_empty()).cloned(),
            || {
                captured(
                    &self.entry,
                    5,
                    Command::new("mise").args(["which", "chrono-pr"]),
                )
            },
            || {
                location(
                    &self.entry,
                    7,
                    "2: provide the installed component executable",
                )
            },
        )?;
        let os = self.variable("RUNNER_OS", 9)?;
        let arch = self.variable("RUNNER_ARCH", 9)?;
        self.platform = process::platform_name(policy::platform(
            os == "Linux",
            os == "macOS",
            arch == "X64",
            arch == "ARM64",
        ))
        .inspect_err(|_| eprintln!("Unsupported chrono-pr platform {os}/{arch}"))?;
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
        process::admission(policy::digest_matches(
            self.digest.as_bytes(),
            checksum.as_bytes(),
        ))
        .inspect_err(|_| {
            eprintln!(
                "chrono-pr {} for {} has {}, expected {}",
                self.version, self.platform, self.digest, checksum
            );
        })
    }
    // verus-boundary bf790c4f268e96c2b8120ab7cf0c2e15eebad35cce29efb06a67a27e412ce38e Bind Git revisions and the event file to candidate and second-parent admission.
    fn candidate(&mut self) -> Result<()> {
        let head = self.comparison_output(22, Command::new("git").args(["rev-parse", "HEAD"]));
        self.sha = self.variable("GITHUB_SHA", 22)?;
        let mut commit = self.sha.clone();
        process::candidate(
            head == self.sha,
            || {
                self.variable("GITHUB_EVENT_NAME", 24)
                    .map(|event| event == "pull_request")
            },
            || {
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
                commit = self.capture(27, Command::new("git").args(["rev-parse", "HEAD^1"]))?;
                let next =
                    self.comparison_output(28, Command::new("git").args(["rev-parse", "HEAD^2"]));
                process::admission(next == head)?;
                println!(
                    "Verified candidate {} for PR #{number} at head {head}",
                    self.sha
                );
                Ok(())
            },
        )?;
        self.commit = commit;
        println!(
            "Verified chrono-pr v{} for {} at {} with {}",
            self.version, self.platform, self.sha, self.digest
        );
        Ok(())
    }
    // verus-boundary ad053674c9f26306a7483a2dafeb4326c1f795e9b8e8f610b52b604c215022eb Pass the executable reminder listing and its jq schema assertion to show_pipe.
    fn reminders(&mut self) -> Result<()> {
        show_pipe(
            &self.entry,
            32,
            Command::new(&self.release).arg("pr-reminders"),
            32,
            &["-e", REMINDERS],
        )
    }
    // verus-boundary f6c036130d0e75433d5cfd0faa4be0d3e8763b5f0e9cabfa52760e320ad28943 Bind gh output and pr-status data to select, landed, reply and pull_status.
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
        let merged = String::from_utf8_lossy(&substitution(reply.stdout)).into_owned();
        let merged = process::select(
            merged.is_empty(),
            || {
                let route = format!("repos/{}/pulls", self.repository);
                self.capture(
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
                )
            },
            || Ok(merged),
        )?;
        let mut parts = merged
            .split('\n')
            .next()
            .unwrap_or("")
            .split_ascii_whitespace();
        self.number = parts.next().unwrap_or("").to_owned();
        self.expected = parts.next().unwrap_or("").to_owned();
        let landed = parts.collect::<Vec<_>>().join(" ");
        process::landed(
            !self.number.is_empty(),
            !self.expected.is_empty(),
            !landed.is_empty(),
        )?;
        println!(
            "Reading PR #{} at {} (merge {landed})",
            self.number, self.expected
        );
        let reply = process::reply(observe(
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
        ));
        let result = document(reply.stdout);
        process::pull_status(
            reply.status,
            || self.diagnostics(&result),
            || {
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
            },
        )
    }
    // verus-boundary a29a71bf66e0fd3d2ba6469b0c271052a164cb708550b0bcca5ef0193876ce95 Use stale_prefix for the altered head and validate the observed client status via admission.
    fn stale(&mut self) -> Result<()> {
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
        process::admission(watch.status == 4)?;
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
    // verus-boundary 2539a97ef89ab7b94198c164add27cd023d7e74c5a03bd982224605986980f82 Bind temporary filesystem identity, SQLite and reminder checks to finish_setup and admission.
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
        process::admission(remaining == "3")
    }
    // verus-boundary 450cd4547dfed3553f60f3005be8d21c7610c7793b5911ad1e4db0f327620576 Supply the push event and dev filter to the GitHub run adapter.
    fn push_run(&mut self) -> Result<()> {
        self.verify_run("push", "branch=dev")
    }
    // verus-boundary 3649a09b5e04e50822c65702ec2e28ce53ff5a24f8e205909ab253b5b560d184 Supply the PR event and observed head filter to the GitHub run adapter.
    fn pull_run(&mut self) -> Result<()> {
        self.verify_run("pull_request", &format!("head_sha={}", self.expected))
    }
}

// verus-boundary 3f8d10e404a1f9624f97781d05934b651bf707121631e3acf2987f0850172c6d Bind environment argv to entry and report final_status after the actual cleanup.
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    process::entry(args.next(), |entry| {
        let mut adoption = Adoption {
            entry,
            args: args.collect(),
            ..Default::default()
        };
        let result = driver::run_checks(&mut adoption);
        let cleanup = adoption.cleanup();
        process::final_status(result, cleanup)
    })
    .into()
}
