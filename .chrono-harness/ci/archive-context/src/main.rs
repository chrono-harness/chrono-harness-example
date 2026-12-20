mod policy;

use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

// Python's JSON decoder accepts these three numeric literals. They never
// equal a required field, but may occur anywhere in an unrelated value.
// verus-boundary 421209c164cb2fc11d6b5a344f0636e0dfb2a80918257a6d996e5f25f50af8b2 Strip the UTF-8 BOM and convert the verified scanner bytes back to text.
fn json_input(raw: &str) -> Cow<'_, str> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    policy::normalize(raw.as_bytes())
        .map(|bytes| {
            Cow::Owned(String::from_utf8(bytes).expect("ASCII replacement preserves UTF-8"))
        })
        .unwrap_or(Cow::Borrowed(raw))
}

// verus-boundary 08f3511a916daa5f34983c41c5540c75ea5a50db5c3c976cc96ec1ad5f71cd00 Supply raw serde_json field values and decoding errors to the verified field predicates and endpoints.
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
        policy::require(policy::string_field(value.as_bytes()), (), || {
            String::from("TypeError: expected string or bytes-like object")
        })?;
        // The decoder may reject an isolated surrogate. Such a string cannot
        // equal an ASCII operation or a lowercase hexadecimal object ID.
        Ok(serde_json::from_str(value).unwrap_or_default())
    };
    let schema_error = "ValueError: expected full check context schema 2";
    let schema = field("schema_version").and_then(|v| {
        policy::require(
            policy::schema_two(v.parse::<f64>().ok().map(f64::to_bits)),
            (),
            || schema_error.to_string(),
        )
    });
    let operation = field("operation").and_then(|v| {
        policy::require(
            policy::delta(
                serde_json::from_str::<String>(v)
                    .unwrap_or_default()
                    .as_bytes(),
            ),
            (),
            || schema_error.to_string(),
        )
    });
    let oid = |name| -> Result<String, String> {
        let value = string(name)?;
        policy::require(policy::valid_oid(value.as_bytes()), value, || {
            format!("ValueError: invalid fixed {name}")
        })
    };
    let base = oid("base");
    let candidate = oid("candidate");
    let tip = field("dev_tip").and_then(|v| {
        policy::require(
            policy::equal_bytes(
                serde_json::from_str::<String>(v)
                    .unwrap_or_default()
                    .as_bytes(),
                base.as_deref().unwrap_or_default().as_bytes(),
            ),
            (),
            || "ValueError: the development tip differs from the base".to_string(),
        )
    });
    policy::endpoints(schema, operation, base, candidate, tip)
}

// verus-boundary 818db4f8fc2a47671671e05a33fc150fe2102fe8f721680c9e2770f4cb88a053 Bind publish to context file writes, GitHub output append and digest logging.
fn archive(
    raw: &str,
    destination: &Path,
    output: impl FnOnce() -> Result<PathBuf, String>,
    log: &mut impl Write,
) -> Result<(), String> {
    policy::publish(
        endpoints(raw),
        || fs::write(destination, raw.as_bytes()).map_err(|e| e.to_string()),
        |candidate, base| {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(output()?)
                .map_err(|e| e.to_string())?;
            writeln!(file, "name=full-round-{candidate}-{base}").map_err(|e| e.to_string())
        },
        || {
            writeln!(
                log,
                "Context SHA-256 {}",
                policy::context_sha256(raw.as_bytes())
            )
            .map_err(|e| e.to_string())
        },
    )
}

// verus-boundary 1c918947b646737f6910b33a754b057698d56e99fc15e69301a5f27588be46f9 Bind the process environment, stderr and exit status to archive and exit_code.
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
    policy::exit_code(result, |e| eprintln!("{e}")).into()
}
