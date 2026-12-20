//! External command stand-ins for the installed-client contract.
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    let name = Path::new(&args[0]).file_name().unwrap().to_str().unwrap();
    let args = &args[1..];
    let root = PathBuf::from(env::var_os("ADOPTION_CASE").unwrap());
    let scenario = env::var("SCENARIO").unwrap();
    let mut calls = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("calls"))
        .unwrap();
    writeln!(calls, "{name} {}", args.join(" ")).unwrap();
    let sha = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let mut stdin = String::new();
    match name {
        "mise" if args[0] == "which" => println!("{}", root.join("bin/release").display()),
        "mise" if args.last().unwrap().ends_with(".version") => println!("1.2.3"),
        "mise" => println!(
            "sha256:{}",
            if scenario == "mismatch" {
                "wrong"
            } else {
                "matched"
            }
        ),
        "shasum" => println!("matched  -"),
        "python3" if args.first().is_some_and(|s| s == "-B") => {
            if args[3] != args[4] {
                eprintln!(
                    "chrono-pr {} for {} has {}, expected {}",
                    args[5], args[6], args[3], args[4]
                );
                return 1.into();
            }
        }
        "python3" if args.first().is_some_and(|s| s == "-c") => {
            std::io::stdin().read_to_string(&mut stdin).unwrap();
            let data: serde_json::Value = serde_json::from_str(&stdin).unwrap();
            for receipt in data["receipts"].as_array().unwrap() {
                let bytes = receipt["stdout_bytes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as u8)
                    .collect::<Vec<_>>();
                if let Ok(reply) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    println!("{reply}");
                }
            }
        }
        "git" => println!(
            "{}",
            match args[1].as_str() {
                "HEAD" => "candidate",
                "HEAD^1" => "base",
                "HEAD^2" =>
                    if scenario == "wrong-parent" {
                        "different"
                    } else {
                        sha
                    },
                unknown => panic!("unexpected rev {unknown}"),
            }
        ),
        "gh" if args.iter().any(|s| {
            s.ends_with("/commits/base/pulls") || s.ends_with("/commits/candidate/pulls")
        }) =>
        {
            println!("[]")
        }
        "gh" if args.iter().any(|s| s == "state=closed") => println!("9\t{sha}\tmerged"),
        "gh" if args.iter().any(|s| s == "event=push") => println!("81\t{sha}"),
        "gh" if args.iter().any(|s| s == "event=pull_request") => println!("82\t{sha}"),
        "release" if args[0] == "pr-reminders" => println!("{{\"pull_requests\":[{{\"pr\":3}}]}}"),
        "release" if args[0] == "pr-status" => {
            if scenario == "pr-fail" {
                println!("{{\"receipts\":[{{\"stdout_bytes\":[123,125]}}]}}");
                return 23.into();
            }
            println!("{{\"pr\":9}}");
        }
        "release" if args[0] == "pr-watch" => {
            println!("{{\"outcome\":\"stale\"}}");
            return 4.into();
        }
        "release" if args[0] == "run-watch" => {
            println!("{{\"outcome\":\"passed\"}}");
            if scenario == "run-fail" {
                return 6.into();
            }
        }
        "jq" if args.first().is_some_and(|s| s == "-er") => println!("9\t{sha}"),
        "jq" => {
            std::io::stdin().read_to_string(&mut stdin).unwrap();
            let query = args.last().unwrap();
            if args[0] == "-r" {
                if scenario != "fallback" {
                    println!("9\t{sha}\tmerged");
                }
            } else if query.starts_with("{pr,") {
                println!("{{\"pr\":9}}");
            } else if args[0] == "-c" {
                if !stdin.is_empty() {
                    println!("{{\"oid\":\"observed\"}}");
                }
            } else if scenario == "pipe-fail" && query.contains("reminders/v1") {
                println!("false");
                return 14.into();
            } else {
                println!("true");
            }
        }
        "mktemp" => {
            let tmp = root.join("temp");
            fs::create_dir(&tmp).unwrap();
            println!("{}", tmp.display());
        }
        "mkdir" if scenario == "replaced-root" => {
            fs::rename(root.join("temp"), root.join("original")).unwrap();
            fs::create_dir(root.join("temp")).unwrap();
            return 21.into();
        }
        "mkdir" if scenario == "nonempty-root" => {
            fs::write(root.join("temp/keep"), b"untouched").unwrap();
            return 22.into();
        }
        "mkdir" => fs::create_dir_all(args.last().unwrap()).unwrap(),
        "sqlite3" if args.len() == 1 => {
            std::io::stdin().read_to_string(&mut stdin).unwrap();
            assert!(
                stdin.contains("unixepoch() - 1")
                    && stdin.contains("'boundary', unixepoch()")
                    && stdin.contains("unixepoch() + 86400")
            );
            fs::write(&args[0], stdin.as_bytes()).unwrap();
        }
        "sqlite3" => println!("{}", if scenario == "db-fail" { "2,3" } else { "3" }),
        "unlink" => fs::remove_file(&args[0]).unwrap(),
        "rmdir" => {
            for p in args {
                fs::remove_dir(p).unwrap();
            }
        }
        other => panic!("unexpected {other} {args:?}"),
    }
    ExitCode::SUCCESS
}
