use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn invoke(dir: &Path, raw: &str, output: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_archive-context"));
    cmd.current_dir(dir).env_clear().env("FULL_CONTEXT", raw);
    if let Some(path) = output {
        cmd.env("GITHUB_OUTPUT", path);
    }
    cmd.output().unwrap()
}

#[test]
fn all_validation_outcomes_keep_the_first_error_and_prior_files() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("output");
    let context = dir.path().join("context.json");
    fs::write(&context, "prior").unwrap();
    fs::write(&output, "before\n").unwrap();
    let base = "a".repeat(40);
    let candidate = "f".repeat(64);
    for (mask, first) in "SSSSSSSSSSSSSSSSOOOOOOOOBBBBCCT+".bytes().enumerate() {
        let raw = json!({
            "schema_version": if mask & 16 != 0 {2} else {1},
            "operation": if mask & 8 != 0 {"validate.delta"} else {"wrong"},
            "base": if mask & 4 != 0 {base.as_str()} else {"A"},
            "candidate": if mask & 2 != 0 {candidate.as_str()} else {"wrong"},
            "dev_tip": if mask & 1 != 0 {base.as_str()} else {"wrong"}
        })
        .to_string();
        let result = invoke(dir.path(), &raw, Some(&output));
        let message = match first {
            b'S' | b'O' => "expected full check context schema 2",
            b'B' => "invalid fixed base",
            b'C' => "invalid fixed candidate",
            b'T' => "the development tip differs from the base",
            _ => {
                assert!(result.status.success());
                assert_eq!(fs::read_to_string(&context).unwrap(), raw);
                assert_eq!(
                    fs::read_to_string(&output).unwrap(),
                    format!("before\nname=full-round-{candidate}-{base}\n")
                );
                continue;
            }
        };
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(result.stderr).unwrap(),
            format!("ValueError: {message}\n")
        );
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read_to_string(&context).unwrap(), "prior");
        assert_eq!(fs::read_to_string(&output).unwrap(), "before\n");
    }
}

#[test]
fn quoted_tokens_and_invalid_trailing_escapes_do_not_mask_failures() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("output");
    let raw = r#"{"schema_version":2,"operation":"validate.delta","base":"NaN","note":"\" Infinity \\","extra":-Infinity}"#;
    let rejected = invoke(dir.path(), raw, Some(&output));
    assert_eq!(rejected.status.code(), Some(1));
    assert_eq!(rejected.stderr, b"ValueError: invalid fixed base\n");
    let bad = invoke(dir.path(), "{\"text\":\"NaN\\", Some(&output));
    assert_eq!(bad.status.code(), Some(1));
    assert!(bad.stdout.is_empty());
    assert!(!output.exists());
    assert!(!dir.path().join("context.json").exists());
}

#[test]
fn output_open_failure_preserves_the_original_without_printing_success() {
    let dir = tempfile::tempdir().unwrap();
    let oid = "c".repeat(40);
    let raw = format!(
        r#"{{"schema_version":2,"operation":"validate.delta","base":"{oid}","candidate":"{oid}","dev_tip":"{oid}","extra":[NaN,Infinity,-Infinity,"\" NaN"]}}"#
    );
    let result = invoke(dir.path(), &raw, Some(dir.path()));
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(!result.stderr.is_empty());
    assert_eq!(
        fs::read(dir.path().join("context.json")).unwrap(),
        raw.as_bytes()
    );
}

#[test]
fn preserves_unicode_bom_whitespace_and_original_digest() {
    let dir = tempfile::tempdir().unwrap();
    let base = "1".repeat(64);
    let candidate = "2".repeat(40);
    let raw = format!(
        "\u{feff}{{\n \"schema_version\":0,\"schema_version\":2e0,\"operation\":\"validate.delta\",\"base\":\"{base}\",\"candidate\":\"{candidate}\",\"dev_tip\":\"{base}\",\"extra\":[\"雪 Infinity\",NaN,Infinity,-Infinity,\"\\ud800\"]\n}}\n"
    );
    let output = dir.path().join("output");
    let result = invoke(dir.path(), &raw, Some(&output));
    assert!(result.status.success(), "{:?}", result.stderr);
    assert_eq!(
        fs::read(dir.path().join("context.json")).unwrap(),
        raw.as_bytes()
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "Context SHA-256 5abf2a31dbd9bf4a9e27a52552baa244d3add9f76103ba05a6c841a520f32521\n"
    );
    let again = invoke(dir.path(), &raw, None);
    assert_eq!(again.status.code(), Some(1));
    assert!(again.stdout.is_empty());
    assert_eq!(
        fs::read(dir.path().join("context.json")).unwrap(),
        raw.as_bytes()
    );
}

#[test]
fn distinguishes_missing_fields_and_oid_types() {
    let tmp = tempfile::tempdir().unwrap();
    for (text, message) in [
        ("{}", "KeyError: 'schema_version'"),
        (r#"{"schema_version":2}"#, "KeyError: 'operation'"),
        (
            r#"{"schema_version":2,"operation":"validate.delta","base":false}"#,
            "TypeError: expected string or bytes-like object",
        ),
    ] {
        let result = invoke(tmp.path(), text, None);
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(result.stderr).unwrap().trim_end(),
            message
        );
        assert!(!tmp.path().join("context.json").exists());
    }
}
