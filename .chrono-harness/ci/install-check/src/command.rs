//! The installer sees these aliases on PATH inside an isolated temporary checkout.
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Install,
    Cargo,
    Locate,
    System,
    Architecture,
    Download,
    Directory,
    Link,
    Reject,
}

#[cfg_attr(verus_keep_ghost, verus_spec(out => ensures
    out == if name@ == "mise"@ && args.len() > 0 && args[0]@ == "install"@ {
        Request::Install
    } else if name@ == "mise"@ && args.len() == 5 && args[0]@ == "exec"@
        && args[1]@ == "--"@ && args[2]@ == "rustup"@ && args[3]@ == "which"@
        && args[4]@ == "cargo"@ { Request::Cargo }
    else if name@ == "mise"@ && args.len() == 2 && args[0]@ == "which"@ { Request::Locate }
    else if name@ == "uname"@ && args.len() == 1 && args[0]@ == "-s"@ { Request::System }
    else if name@ == "uname"@ && args.len() == 1 && args[0]@ == "-m"@ { Request::Architecture }
    else if name@ == "curl"@ && args.len() == 4 && args[0]@ == "-fsSL"@ && args[2]@ == "-o"@ {
        Request::Download
    } else if name@ == "dirname"@ && args.len() == 2 && args[0]@ == "--"@ { Request::Directory }
    else if name@ == "ln"@ && args.len() == 3 && args[0]@ == "-sfn"@ { Request::Link }
    else { Request::Reject }
))]
fn request(name: &str, args: &[String]) -> Request {
    if name == "mise" {
        if args.len() > 0 && args[0].as_str() == "install" {
            return Request::Install;
        }
        if args.len() == 2 && args[0].as_str() == "which" {
            return Request::Locate;
        }
        if args.len() == 5
            && args[0].as_str() == "exec"
            && args[1].as_str() == "--"
            && args[2].as_str() == "rustup"
            && args[3].as_str() == "which"
            && args[4].as_str() == "cargo"
        {
            return Request::Cargo;
        }
    } else if name == "uname" && args.len() == 1 {
        if args[0].as_str() == "-s" {
            return Request::System;
        }
        if args[0].as_str() == "-m" {
            return Request::Architecture;
        }
    } else if name == "curl"
        && args.len() == 4
        && args[0].as_str() == "-fsSL"
        && args[2].as_str() == "-o"
    {
        return Request::Download;
    } else if name == "dirname" && args.len() == 2 && args[0].as_str() == "--" {
        return Request::Directory;
    } else if name == "ln" && args.len() == 3 && args[0].as_str() == "-sfn" {
        return Request::Link;
    }
    Request::Reject
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires install.requires(()), cargo.requires(()), locate.requires(()),
        uname.requires(("TEST_OS",)), uname.requires(("TEST_ARCH",)),
        download.requires(()), directory.requires(()), remove.requires(()), link.requires(()),
    ensures match action {
        Request::Reject => out == Ok(1u8),
        Request::Download => match out {
            Ok(code) => code == 6 && download.ensures((), Ok(())),
            Err(error) => download.ensures((), Err(error)),
        },
        _ => {
            let effect = match out { Ok(_) => Ok(()), Err(error) => Err(error) };
            &&& out.is_ok() ==> out == Ok(0u8)
            &&& match action {
                Request::Install => install.ensures((), effect),
                Request::Cargo => cargo.ensures((), effect),
                Request::Locate => locate.ensures((), effect),
                Request::System => uname.ensures(("TEST_OS",), effect),
                Request::Architecture => uname.ensures(("TEST_ARCH",), effect),
                Request::Directory => directory.ensures((), effect),
                Request::Link => (effect.is_err() && remove.ensures((), effect))
                    || (remove.ensures((), Ok(())) && link.ensures((), effect)),
                _ => false,
            }
        },
    }
))]
fn dispatch<E, I, C, L, U, D, P, R, S>(
    action: Request,
    install: I,
    cargo: C,
    locate: L,
    uname: U,
    download: D,
    directory: P,
    remove: R,
    link: S,
) -> Result<u8, E>
where
    I: FnOnce() -> Result<(), E>,
    C: FnOnce() -> Result<(), E>,
    L: FnOnce() -> Result<(), E>,
    U: FnOnce(&'static str) -> Result<(), E>,
    D: FnOnce() -> Result<(), E>,
    P: FnOnce() -> Result<(), E>,
    R: FnOnce() -> Result<(), E>,
    S: FnOnce() -> Result<(), E>,
{
    match action {
        Request::Install => install()?,
        Request::Cargo => cargo()?,
        Request::Locate => locate()?,
        Request::System => uname("TEST_OS")?,
        Request::Architecture => uname("TEST_ARCH")?,
        Request::Download => {
            download()?;
            return Ok(6);
        }
        Request::Directory => directory()?,
        Request::Link => {
            remove()?;
            link()?;
        }
        Request::Reject => return Ok(1),
    }
    Ok(0)
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires save_data.requires(()), log.requires(()), exists.requires(()),
        forall|p: T| copy.requires((p,)),
    ensures match recipe {
        None => save_data.ensures((), out),
        Some(p) => (out.is_err() && log.ensures((), out)) ||
            (log.ensures((), Ok(())) && ((exists.ensures((), false) && out == Ok(()))
                || (exists.ensures((), true) && copy.ensures((p,), out)))),
    }
))]
fn installation<T, E, S, L, F, C>(
    recipe: Option<T>,
    save_data: S,
    log: L,
    exists: F,
    copy: C,
) -> Result<(), E>
where
    S: FnOnce() -> Result<(), E>,
    L: FnOnce() -> Result<(), E>,
    F: FnOnce() -> bool,
    C: FnOnce(T) -> Result<(), E>,
{
    match recipe {
        None => save_data(),
        Some(path) => {
            log()?;
            if exists() {
                copy(path)?;
            }
            Ok(())
        }
    }
}

#[cfg(not(verus_keep_ghost))]
mod native {
    use std::env;
    use std::fs::{self, OpenOptions};
    use std::io::{self, Write};
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    // verus-boundary c9dc3bb55a2fe44a0815fb462c2d994d0d57ef570b5d3dcc318ef47cf1378e34 Append one line to the fixture log through std::fs.
    fn record(text: &str) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(env::var_os("INSTALL_CALLS").unwrap())?;
        writeln!(file, "{text}")
    }

    use super::{dispatch, installation, request};

    // verus-boundary f8801cc5e449647891817bdea48b27daacd364510156db6901ace68b4f2d663d Bind argv, environment, stdout and filesystem calls to request, dispatch and installation.
    pub(super) fn execute() -> io::Result<u8> {
        let mut argv = env::args();
        let command = argv.next().unwrap();
        let name = Path::new(&command).file_name().unwrap().to_str().unwrap();
        let args: Vec<_> = argv.collect();
        let data = || PathBuf::from(env::var_os("MISE_DATA_DIR").unwrap());
        dispatch(
            request(name, &args),
            || {
                let storage = data();
                installation(
                    env::var_os("INSTALL_RECIPE"),
                    || {
                        fs::write(
                            env::var_os("INSTALL_CALLS").unwrap(),
                            storage.as_os_str().as_encoded_bytes(),
                        )
                    },
                    || record(&args[1..].join(" ")),
                    || Path::new("mise.toml").is_file(),
                    |used| fs::copy("mise.toml", used).map(|_| ()),
                )
            },
            || {
                println!("{}", data().join("cargo").display());
                Ok(())
            },
            || {
                println!("{}", data().join(&args[1]).display());
                Ok(())
            },
            |key| {
                println!("{}", env::var(key).unwrap());
                Ok(())
            },
            || record(&args[1]),
            || {
                println!("{}", Path::new(&args[1]).parent().unwrap().display());
                Ok(())
            },
            || fs::remove_file(&args[2]),
            || symlink(&args[1], &args[2]),
        )
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 669aecec37d9a2a437ce94be22a3f3946d30368aff21600893c55b02e6715915 Forward diagnostics to stderr and convert the verified status to ExitCode.
fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(exit(native::execute(), |error| eprintln!("{error}")))
}

#[cfg_attr(verus_keep_ghost, verus_spec(code =>
    requires forall|e: E| report.requires((e,)),
    ensures code == match outcome { Ok(value) => value, Err(_) => 1u8 },
))]
fn exit<E, F: FnOnce(E)>(outcome: Result<u8, E>, report: F) -> u8 {
    match outcome {
        Ok(code) => code,
        Err(error) => {
            report(error);
            1
        }
    }
}
