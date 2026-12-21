//! External command observations for the Bash entry point.
#[cfg(verus_keep_ghost)]
use super::pr_adoption_policy::{Platform, check, joined_output, pipe_status};
#[cfg(not(verus_keep_ghost))]
use crate::policy::{Platform, check, joined_output, pipe_status};
use vstd::prelude::*;

pub type Result<T> = std::result::Result<T, u8>;

verus! {
pub struct Reply {
    pub status: u8,
    pub stdout: Vec<u8>,
}

pub fn admission(accepted: bool) -> (out: Result<()>)
    ensures out == if accepted { Ok(()) } else { Err(1u8) },
{
    if accepted { Ok(()) } else { Err(1) }
}

pub fn platform_name(platform: Platform) -> (out: Result<&'static str>)
    ensures match platform {
        Platform::Linux => out == Ok("linux-x64"),
        Platform::Mac => out == Ok("macos-arm64"),
        Platform::Unsupported => out == Err(1u8),
    },
{
    match platform {
        Platform::Linux => Ok("linux-x64"),
        Platform::Mac => Ok("macos-arm64"),
        Platform::Unsupported => Err(1),
    }
}

pub fn entry<T, F: FnOnce(T) -> u8>(arg: Option<T>, run: F) -> (status: u8)
    requires forall|v: T| run.requires((v,)),
    ensures match arg { None => status == 2u8, Some(v) => run.ensures((v,), status) },
{
    match arg { None => 2, Some(v) => run(v) }
}

pub fn select<T, F: FnOnce() -> T, G: FnOnce() -> T>(
    condition: bool, yes: F, no: G,
) -> (out: T)
    requires yes.requires(()), no.requires(()),
    ensures if condition { yes.ensures((), out) } else { no.ensures((), out) },
{
    if condition { yes() } else { no() }
}

pub fn release<T, F: FnOnce() -> Result<T>, G: FnOnce()>(
    no_args: bool, explicit: Option<T>, locate: F, missing: G,
) -> (out: Result<T>)
    requires locate.requires(()), missing.requires(()),
    ensures if no_args { locate.ensures((), out) } else {
        match explicit { Some(value) => out == Ok(value), None => out == Err(1u8) }
    },
{
    if no_args { locate() } else { required_value(explicit, missing) }
}

pub fn revision(actual: &str, expected: &str) -> (out: Result<()>)
    ensures out == if actual@ == expected@ { Ok(()) } else { Err(1u8) },
{
    admission(actual == expected)
}

pub fn candidate<F: FnOnce() -> Result<String>, P: FnOnce() -> Result<()>>(
    actual: &str, expected: &str, pull_event: F, verify_parents: P,
) -> (out: Result<()>)
    requires pull_event.requires(()), verify_parents.requires(()),
    ensures if actual@ != expected@ { out == Err(1u8) } else {
        (out.is_err() && exists|code: u8| out == Err(code) && pull_event.ensures((), Err(code))) ||
        (exists|event: String| #[trigger] pull_event.ensures((), Ok(event)) &&
            if event@ == "pull_request"@ { verify_parents.ensures((), out) } else { out == Ok(()) })
    },
{
    revision(actual, expected)?;
    let event = pull_event()?;
    assert(pull_event.ensures((), Ok(event)));
    if event.as_str() == "pull_request" { verify_parents() } else { Ok(()) }
}

pub fn landed(number: &str, head: &str, merge: &str) -> (out: Result<()>)
    ensures out == if number@ != ""@ && head@ != ""@ && merge@ == ""@ { Err(1u8) } else { Ok(()) },
{
    admission(number == "" || head == "" || merge != "")
}

pub fn run_row(number: &str, head: &str) -> (out: Result<()>)
    ensures out == if number@ != ""@ && head@ == ""@ { Err(1u8) } else { Ok(()) },
{
    admission(number == "" || head != "")
}

pub fn stale_status(code: u8) -> (out: Result<()>)
    ensures out.is_ok() == (code == 4), out.is_err() ==> out == Err(1u8),
{
    admission(code == 4)
}

pub fn remaining_reminders(numbers: &str) -> (out: Result<()>)
    ensures out.is_ok() == (numbers@ == "3"@), out.is_err() ==> out == Err(1u8),
{
    admission(numbers == "3")
}

pub fn reply(result: Result<Reply>) -> (out: Reply)
    ensures match result {
        Ok(r) => out == r,
        Err(status) => out.status == status && out.stdout@.len() == 0,
    },
{
    match result {
        Ok(r) => r,
        Err(status) => Reply { status, stdout: Vec::new() },
    }
}

pub fn pull_status<D: FnOnce() -> Result<()>, V: FnOnce() -> Result<()>>(
    status: u8, diagnostics: D, verify: V,
) -> (out: Result<()>)
    requires diagnostics.requires(()), verify.requires(()),
    ensures if status == 0 { verify.ensures((), out) } else {
        (out.is_err() && diagnostics.ensures((), out)) ||
        (diagnostics.ensures((), Ok(())) && out == Err(status))
    },
{
    if status != 0 {
        diagnostics()?;
        Err(status)
    } else { verify() }
}

pub fn cleanup<T, C: FnOnce(T) -> Result<()>>(fixture: Option<T>, clean: C) -> (out: Result<()>)
    requires forall|root: T| clean.requires((root,)),
    ensures match fixture { None => out == Ok(()), Some(root) => clean.ensures((root,), out) },
{
    match fixture { None => Ok(()), Some(root) => clean(root) }
}

pub fn remove_fixture<U: FnOnce() -> Result<()>, R: FnOnce() -> Result<()>>(
    database: bool, unlink: U, rmdir: R,
) -> (out: Result<()>)
    requires unlink.requires(()), rmdir.requires(()),
    ensures (database && out.is_err() && unlink.ensures((), out)) ||
        ((!database || unlink.ensures((), Ok(()))) && rmdir.ensures((), out)),
{
    if database { unlink()?; }
    rmdir()
}

pub fn receipts<T, H: FnOnce(T) -> Vec<u8>, M: FnOnce()>(
    decoded: Option<Option<T>>, handle: H, missing: M,
) -> (out: Vec<u8>)
    requires forall|rows: T| handle.requires((rows,)), missing.requires(()),
    ensures match decoded {
        None => out@.len() == 0,
        Some(None) => out@.len() == 0 && missing.ensures((), ()),
        Some(Some(rows)) => handle.ensures((rows,), out),
    },
{
    match decoded {
        None => Vec::new(),
        Some(None) => { missing(); Vec::new() },
        Some(Some(rows)) => handle(rows),
    }
}

/// No input must preserve any pipe already connected by the caller.
/// Some(empty) must instead supply EOF on a new pipe.
pub fn capture<'a, C, T, N, P>(
    command: C, input: Option<&'a [u8]>, inherit: N, pipe: P,
) -> (out: T)
    where N: FnOnce(C) -> T, P: FnOnce(C, &'a [u8]) -> T,
    requires match input {
        Some(bytes) => pipe.requires((command, bytes)),
        None => inherit.requires((command,)),
    },
    ensures match input {
        Some(bytes) => pipe.ensures((command, bytes), out),
        None => inherit.ensures((command,), out),
    },
{
    match input {
        Some(bytes) => pipe(command, bytes),
        None => inherit(command),
    }
}

/// Always wait for both sides. Classify a writer failure only after the join.
pub fn wait_and_join<T, E, W, J, B>(wait: W, join: J, broken_pipe: B)
    -> (result: std::result::Result<T, E>)
    where W: FnOnce() -> std::result::Result<T, E>,
          J: FnOnce() -> std::result::Result<(), E>, B: FnOnce(&E) -> bool,
    requires wait.requires(()), join.requires(()), forall|e: &E| broken_pipe.requires((e,)),
    ensures exists|child: std::result::Result<T, E>, writer: std::result::Result<(), E>|
        #[trigger] wait.ensures((), child) && #[trigger] join.ensures((), writer)
        && match (child, writer) {
            (Err(e), _) => result == Err(e),
            (Ok(output), Ok(())) => result == Ok(output),
            (Ok(output), Err(error)) =>
                (broken_pipe.ensures((&error,), true) && result == Ok(output))
                || (broken_pipe.ensures((&error,), false) && result == Err(error)),
        },
{
    let output = wait();
    let sent = join();
    let failure = match sent {
        Err(error) => {
            let broken = broken_pipe(&error);
            Some((error, broken))
        },
        Ok(()) => None,
    };
    joined_output(output, failure)
}

pub fn required_value<T, F: FnOnce()>(value: Option<T>, report: F) -> (out: Result<T>)
    requires report.requires(()),
    ensures out == match value { Some(text) => Ok(text), None => Err(1u8) },
{
    match value {
        Some(text) => Ok(text),
        None => { report(); Err(1) }
    }
}

pub open spec fn pipe_result(producer: Result<u8>, consumer: Result<Reply>, out: Result<Reply>) -> bool {
    match producer {
        Err(error) => out == Err(error),
        Ok(first) => out.is_ok() && match consumer {
            Ok(second) => out.unwrap().stdout@ == second.stdout@
                && out.unwrap().status == if second.status != 0 { second.status } else { first },
            Err(error) => out.unwrap().status == error && out.unwrap().stdout@.len() == 0,
        },
    }
}

pub fn pipeline(producer: Result<u8>, consumer: Result<Reply>) -> (out: Result<Reply>)
    ensures pipe_result(producer, consumer, out),
{
    let first = producer?;
    match consumer {
        Ok(second) => Ok(Reply {
            status: pipe_status(first, second.status),
            stdout: second.stdout,
        }),
        Err(status) => Ok(Reply { status, stdout: Vec::new() }),
    }
}

/// After a failed start the consumer receives EOF. Otherwise always reap the
/// producer, even if launching or waiting for the consumer failed.
pub fn connect<C, P, F, W>(
    producer: Result<(C, P)>, empty: P, consume: F, wait: W,
) -> (out: Result<Reply>)
    where F: FnOnce(P) -> Result<Reply>, W: FnOnce(C) -> Result<u8>,
    requires match producer {
        Ok((child, pipe)) => consume.requires((pipe,)) && wait.requires((child,)),
        Err(_) => consume.requires((empty,)),
    },
    ensures match producer {
        Ok((child, pipe)) => exists|second: Result<Reply>, first: Result<u8>|
            #[trigger] consume.ensures((pipe,), second) && #[trigger] wait.ensures((child,), first)
            && pipe_result(first, second, out),
        Err(status) => exists|second: Result<Reply>| #[trigger] consume.ensures((empty,), second)
            && match second {
                Err(error) => out == Err(error),
                Ok(_) => pipe_result(Ok(status), second, out),
            },
    },
{
    match producer {
        Ok((child, pipe)) => {
            let second = consume(pipe);
            let first = wait(child);
            pipeline(first, second)
        },
        Err(status) => {
            let second = consume(empty)?;
            pipeline(Ok(status), Ok(second))
        },
    }
}

pub fn checked_status(observed: Result<u8>) -> (out: Result<()>)
    ensures out == match observed {
        Err(error) => Err(error),
        Ok(status) => if status == 0 { Ok(()) } else { Err(status) },
    },
{
    check(observed?)
}

pub type DirectoryId = (u64, u64);

/// A missing observation is never evidence of ownership.
pub fn same_directory(created: DirectoryId, current: Option<DirectoryId>) -> (same: bool)
    ensures same == (current == Some(created)),
{
    match current {
        Some((dev, ino)) => dev == created.0 && ino == created.1,
        None => false,
    }
}

/// Only an unsuccessful mkdir can leave an unregistered root. Never replace
/// its failure with the result of the best-effort empty-directory removal.
pub fn finish_setup<I, R>(mkdir: Result<()>, created: Option<DirectoryId>, inspect: I, remove_empty: R)
    -> (out: Result<()>)
    where I: FnOnce() -> Option<DirectoryId>, R: FnOnce(Option<DirectoryId>),
    requires
        inspect.requires(()),
        forall|now: Option<DirectoryId>| mkdir.is_err() && created.is_some() && now == created
            ==> #[trigger] remove_empty.requires((now,)),
    ensures
        out == mkdir,
        match (mkdir, created) {
            (Err(_), Some(id)) => exists|now: Option<DirectoryId>|
                #[trigger] inspect.ensures((), now)
                    && (now == Some(id) ==> remove_empty.ensures((now,), ())),
            _ => true,
        },
{
    if let (Err(_), Some(id)) = (mkdir, created) {
        let now = inspect();
        if same_directory(id, now) {
            remove_empty(now);
        }
    }
    mkdir
}

pub fn final_status(checks: Result<()>, cleanup: Result<()>) -> (status: u8)
    ensures status == match (checks, cleanup) {
        (_, Err(error)) => error,
        (Err(error), Ok(())) => error,
        (Ok(()), Ok(())) => 0u8,
    },
{
    match cleanup {
        Err(code) => code,
        Ok(()) => match checks { Err(code) => code, Ok(()) => 0 },
    }
}
}

#[cfg(not(verus_keep_ghost))]
pub use native::*;

#[cfg(not(verus_keep_ghost))]
mod native {
    use super::{Reply, Result, capture, checked_status, required_value, wait_and_join};
    use crate::policy::{shell_exit, start_failure};
    use std::{
        ffi::{OsStr, OsString},
        fs::File,
        io::Write,
        os::unix::process::ExitStatusExt,
        path::Path,
        process::{Command, ExitStatus, Stdio},
    };

    // verus-boundary 3e60947113d36483a94246636977ba77500b4226e36a64808512bd565d87834b Read Unix exit and signal fields for shell_exit.
    pub fn code(status: ExitStatus) -> u8 {
        shell_exit(status.code(), status.signal())
    }

    // verus-boundary 1cb37ba77d1268526f7bc279074a528963d7b16c969165851874205599db6b31 Render the shell source location and diagnostic on stderr.
    pub fn location(entry: &OsStr, line: u32, reason: impl std::fmt::Display) {
        eprintln!("{}: line {line}: {reason}", Path::new(entry).display());
    }

    // verus-boundary 4b7ee5810c64fe26f87ff110a3ed9d7f43efec0c27cf379417d9254dfb9032ee Read a native environment value and bind the required_value diagnostic.
    pub fn required(entry: &OsStr, name: &str, line: u32) -> Result<OsString> {
        required_value(std::env::var_os(name), || {
            location(entry, line, format_args!("{name}: unbound variable"));
        })
    }

    // verus-boundary 9c21ffe9e9df2efc35fb674dcc2a74817e085bdd027c8a68bf547509fac085b4 Supply OS error kinds and program path components to start_failure and print its reason.
    pub fn launch_error(entry: &OsStr, command: &Command, line: u32, error: std::io::Error) -> u8 {
        let program = Path::new(command.get_program());
        let (status, reason) = start_failure(
            error.kind() == std::io::ErrorKind::NotFound,
            error.kind() == std::io::ErrorKind::PermissionDenied,
            program.components().count() == 1,
        );
        location(entry, line, format_args!("{}: {reason}", program.display()));
        status
    }

    // verus-boundary 4c39fa6d67dcbad4e5b35c90404c0ad226a0548207455f7c53304d5bed94eda0 Render the native file error without the platform errno suffix on stderr.
    pub fn io_error(entry: &OsStr, line: u32, path: &OsStr, error: std::io::Error) -> u8 {
        let text = error.to_string();
        let reason = text.split(" (os error ").next().unwrap_or(&text);
        location(
            entry,
            line,
            format_args!("{}: {reason}", Path::new(path).display()),
        );
        1
    }

    // verus-boundary 7d7a65f50c490c13c39c53242d4bd2505eea72ae770063ce1219d7c7ff8d7b0c Bind capture and wait_and_join to Command, scoped stdin writer, OS pipe kind and raw Output.
    pub fn observe(
        entry: &OsStr,
        line: u32,
        command: &mut Command,
        input: Option<&[u8]>,
    ) -> Result<Reply> {
        command.stdout(Stdio::piped()).stderr(Stdio::inherit());
        let output = capture(
            &mut *command,
            input,
            |cmd| cmd.spawn()?.wait_with_output(),
            |cmd, bytes| {
                let mut child = cmd.stdin(Stdio::piped()).spawn()?;
                let mut stdin = child.stdin.take().expect("piped child stdin");
                std::thread::scope(|scope| {
                    let writer = scope.spawn(move || stdin.write_all(bytes));
                    wait_and_join(
                        || child.wait_with_output(),
                        || writer.join().expect("stdin writer"),
                        |error| error.kind() == std::io::ErrorKind::BrokenPipe,
                    )
                })
            },
        )
        .map_err(|error| launch_error(entry, command, line, error))?;
        Ok(Reply {
            status: code(output.status),
            stdout: output.stdout,
        })
    }

    // verus-boundary 60a70a97110ceeb08847ed12a85efbef631e351cb3d8d25b7329bda669e4f8fd Feed Command::status or its launch diagnostic to checked_status.
    pub fn run(entry: &OsStr, line: u32, command: &mut Command) -> Result<()> {
        checked_status(
            command
                .status()
                .map(code)
                .map_err(|e| launch_error(entry, command, line, e)),
        )
    }

    // verus-boundary db23ff0f5c80f942206dc25396174809761b00ca15f4b81d938b2f3709c68d10 Open a file and attach its path to the native I/O error.
    pub fn read_input(entry: &OsStr, line: u32, path: &OsStr) -> Result<File> {
        File::open(path).map_err(|e| io_error(entry, line, path, e))
    }
}
