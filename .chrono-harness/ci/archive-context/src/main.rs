mod policy;

use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

// Python's JSON decoder accepts these three numeric literals. They never
// equal a required field, but may occur anywhere in an unrelated value.
fn json_input(raw: &str) -> Cow<'_, str> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let bytes = raw.as_bytes();
    let mut out = String::new();
    let mut last = 0;
    let mut quoted = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if quoted => i += 1,
            b'"' => quoted = !quoted,
            b'N' | b'I' | b'-' if !quoted => {
                if let Some(token) = ["NaN", "Infinity", "-Infinity"]
                    .iter()
                    .find(|s| bytes[i..].starts_with(s.as_bytes()))
                {
                    out.push_str(&raw[last..i]);
                    out.push_str("null");
                    i += token.len();
                    last = i;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if last == 0 {
        Cow::Borrowed(raw)
    } else {
        out.push_str(&raw[last..]);
        Cow::Owned(out)
    }
}

fn endpoints(raw: &str) -> Result<(String, String), String> {
    let input = json_input(raw);
    let fields: BTreeMap<String, &RawValue> =
        serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let field = |name: &str| {
        fields
            .get(name)
            .map(|v| v.get())
            .ok_or_else(|| format!("KeyError: '{name}'"))
    };
    let string = |name| -> Result<String, String> {
        let value = field(name)?;
        if !value.starts_with('"') {
            return Err("TypeError: expected string or bytes-like object".into());
        }
        // The decoder may reject an isolated surrogate. Such a string cannot
        // equal an ASCII operation or a lowercase hexadecimal object ID.
        Ok(serde_json::from_str(value).unwrap_or_default())
    };
    let schema_error = "ValueError: expected full check context schema 2";
    let schema = field("schema_version").and_then(|v| {
        if v.parse::<f64>() == Ok(2.0) {
            Ok(())
        } else {
            Err(schema_error.into())
        }
    });
    let operation = field("operation").and_then(|v| {
        if serde_json::from_str::<String>(v).ok().as_deref() == Some("validate.delta") {
            Ok(())
        } else {
            Err(schema_error.into())
        }
    });
    let oid = |name| -> Result<String, String> {
        let value = string(name)?;
        if policy::valid_oid(value.as_bytes()) {
            Ok(value)
        } else {
            Err(format!("ValueError: invalid fixed {name}"))
        }
    };
    let base = oid("base");
    let candidate = oid("candidate");
    let tip = field("dev_tip").and_then(|v| {
        if serde_json::from_str::<String>(v).ok().as_ref() == base.as_ref().ok() {
            Ok(())
        } else {
            Err("ValueError: the development tip differs from the base".into())
        }
    });
    let outcomes = [
        schema.as_ref(),
        operation.as_ref(),
        base.as_ref().map(|_| &()),
        candidate.as_ref().map(|_| &()),
        tip.as_ref(),
    ];
    if let Some(i) = policy::first_invalid(&outcomes.map(|r| r.is_ok())) {
        return Err(outcomes[i].unwrap_err().clone());
    }
    Ok((base?, candidate?))
}

fn archive(
    raw: &str,
    destination: &Path,
    output: impl FnOnce() -> Result<PathBuf, String>,
    log: &mut impl Write,
) -> Result<(), String> {
    let (base, candidate) = endpoints(raw)?;
    fs::write(destination, raw.as_bytes()).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(output()?)
        .map_err(|e| e.to_string())?;
    writeln!(file, "name=full-round-{candidate}-{base}").map_err(|e| e.to_string())?;
    writeln!(log, "Context SHA-256 {:x}", Sha256::digest(raw.as_bytes())).map_err(|e| e.to_string())
}

fn main() -> std::process::ExitCode {
    let result = env::var("FULL_CONTEXT")
        .map_err(|e| e.to_string())
        .and_then(|raw| {
            archive(
                &raw,
                Path::new("context.json"),
                || {
                    env::var_os("GITHUB_OUTPUT")
                        .map(PathBuf::from)
                        .ok_or_else(|| "KeyError: 'GITHUB_OUTPUT'".into())
                },
                &mut io::stdout().lock(),
            )
        });
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
