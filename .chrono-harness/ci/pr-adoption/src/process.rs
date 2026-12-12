//! External command observations for the Bash entry point.
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io::Write,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{Command, ExitStatus, Stdio},
};

pub type Result<T> = std::result::Result<T, u8>;

pub fn code(status: ExitStatus) -> u8 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)) as u8
}

pub fn check(status: u8) -> Result<()> {
    if status == 0 { Ok(()) } else { Err(status) }
}

pub fn location(entry: &OsStr, line: u32, reason: impl std::fmt::Display) {
    eprintln!("{}: line {line}: {reason}", Path::new(entry).display());
}

pub fn required(entry: &OsStr, name: &str, line: u32) -> Result<OsString> {
    std::env::var_os(name).ok_or_else(|| {
        location(entry, line, format_args!("{name}: unbound variable"));
        1
    })
}

pub fn launch_error(entry: &OsStr, command: &Command, line: u32, error: std::io::Error) -> u8 {
    let program = Path::new(command.get_program());
    let (status, reason) = match error.kind() {
        std::io::ErrorKind::NotFound if program.components().count() == 1 => {
            (127, "command not found")
        }
        std::io::ErrorKind::NotFound => (127, "No such file or directory"),
        std::io::ErrorKind::PermissionDenied => (126, "Permission denied"),
        _ => (1, "could not start command"),
    };
    location(entry, line, format_args!("{}: {reason}", program.display()));
    status
}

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

pub struct Reply {
    pub status: u8,
    pub stdout: Vec<u8>,
}

pub fn observe(
    entry: &OsStr,
    line: u32,
    command: &mut Command,
    input: Option<&[u8]>,
) -> Result<Reply> {
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::inherit());
    let mut child = command
        .spawn()
        .map_err(|e| launch_error(entry, command, line, e))?;
    let (sent, output) = std::thread::scope(|scope| {
        let writer = input.map(|bytes| {
            let mut stdin = child.stdin.take().unwrap();
            scope.spawn(move || stdin.write_all(bytes))
        });
        let out = child.wait_with_output();
        (writer.map(|w| w.join().expect("stdin writer")), out)
    });
    let output = output.map_err(|e| launch_error(entry, command, line, e))?;
    if let Some(Err(error)) = sent {
        if error.kind() != std::io::ErrorKind::BrokenPipe {
            return Err(launch_error(entry, command, line, error));
        }
    }
    Ok(Reply {
        status: code(output.status),
        stdout: output.stdout,
    })
}

pub fn substitution(mut data: Vec<u8>) -> Vec<u8> {
    while data.last() == Some(&b'\n') {
        data.pop();
    }
    data
}

pub fn run(entry: &OsStr, line: u32, command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .map_err(|e| launch_error(entry, command, line, e))?;
    check(code(status))
}

pub fn read_input(entry: &OsStr, line: u32, path: &OsStr) -> Result<File> {
    File::open(path).map_err(|e| io_error(entry, line, path, e))
}
