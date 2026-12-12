//! The installer sees these aliases on PATH inside an isolated temporary checkout.
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn record(text: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(env::var_os("INSTALL_CALLS").unwrap())?;
    writeln!(file, "{text}")
}

fn mise(args: &[String]) -> io::Result<u8> {
    let data = PathBuf::from(env::var_os("MISE_DATA_DIR").unwrap());
    match args {
        [cmd, tools @ ..] if cmd == "install" => {
            if let Some(used) = env::var_os("INSTALL_RECIPE") {
                record(&tools.join(" "))?;
                if Path::new("mise.toml").is_file() {
                    fs::copy("mise.toml", used)?;
                }
            } else {
                fs::write(
                    env::var_os("INSTALL_CALLS").unwrap(),
                    data.as_os_str().as_encoded_bytes(),
                )?;
            }
        }
        [cmd, flag, tool, which, cargo]
            if (
                cmd.as_str(),
                flag.as_str(),
                tool.as_str(),
                which.as_str(),
                cargo.as_str(),
            ) == ("exec", "--", "rustup", "which", "cargo") =>
        {
            println!("{}", data.join("cargo").display())
        }
        [cmd, name] if cmd == "which" => println!("{}", data.join(name).display()),
        _ => return Ok(1),
    }
    Ok(0)
}

fn run() -> io::Result<u8> {
    let mut argv = env::args();
    let command = argv.next().unwrap();
    let args: Vec<_> = argv.collect();
    match (
        Path::new(&command).file_name().unwrap().to_str().unwrap(),
        args.as_slice(),
    ) {
        ("mise", _) => mise(&args),
        ("uname", [flag]) => {
            let key = match flag.as_str() {
                "-s" => "TEST_OS",
                "-m" => "TEST_ARCH",
                _ => return Ok(1),
            };
            println!("{}", env::var(key).unwrap());
            Ok(0)
        }
        ("curl", [opts, url, output, _]) if opts == "-fsSL" && output == "-o" => {
            record(url)?;
            Ok(6)
        }
        ("dirname", [flag, path]) if flag == "--" => {
            println!("{}", Path::new(path).parent().unwrap().display());
            Ok(0)
        }
        ("ln", [flags, target, link]) if flags == "-sfn" => {
            fs::remove_file(link)?;
            symlink(target, link)?;
            Ok(0)
        }
        _ => Ok(1),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
