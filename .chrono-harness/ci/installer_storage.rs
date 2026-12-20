#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene))]
//! Host policies for the standalone example, template adoption and archive context.
use vstd::prelude::*;

#[path = "../../.github/template-verifier/src/policy.rs"]
mod template_verifier_policy;
#[path = "../../.github/template-verifier/src/driver.rs"]
mod template_verifier_driver;
#[path = "host-policy/src/decision.rs"]
mod host_predicate;
#[path = "install-check/src/order.rs"]
mod install_check_order;
#[path = "install-check/src/command.rs"]
mod installer_command;

#[path = "pr-adoption/src/policy.rs"]
mod pr_adoption_policy;
#[path = "pr-adoption/src/process.rs"]
mod pr_adoption_process;
#[path = "pr-adoption/src/driver.rs"]
mod pr_adoption_driver;

#[path = "archive-context/src/policy.rs"]
mod archive_policy;
#[path = "archive-context/src/driver.rs"]
mod archive_driver;
#[path = "archive-context/src/python_trace.rs"]
mod archive_trace;

// The Python example reads its whitespace and example inputs from these rows.
macro_rules! host_projection {
    () => { r#"0009 000A 000B 000C 000D 001C 001D 001E 001F 0020 0085 00A0 1680 2000 2001 2002 2003 2004 2005 2006 2007 2008 2009 200A 2028 2029 202F 205F 3000
[["  hello  ","hello"],["\t\n",""],["  hello world\n","hello world"],["\u001c\u200aword\u3000","word"],["\u200bword\u200b","\u200bword\u200b"]]
"# };
}

macro_rules! admission_projection {
    () => { r#"decision ra
"# };
}

macro_rules! adoption_projection {
    () => { r#"source "gh:chrono-harness/chrono-harness-copier"
tag pattern v\d+\.\d+\.\d+(?:-alpha\.\d+)?
ref equal
commit pattern [0-9a-f]{40}
guide "CLAUDE.md"
guide-pair equal
file equal
local-retention literal-false
native-retention 0
standalone-retention false
second-maintenance false
setup equal
auto-install literal-false
tools equal
executable equal
usage true
exact-names ["_chrono_pins_sha256","_chrono_request_sha256","chrono-diagnostics"]
exact-version equal
trace ["\"ready\"","\"flush\"","{\"finished\":[]}"]
stable-names ["_chrono_pins_sha256","_chrono_request_sha256","chrono-diagnostics"]
stable-version pattern [0-9]+[.][0-9]+[.][0-9]+
checked-version equal
"# };
}

macro_rules! adoption_examples {
    () => { r#"[["source","elsewhere",false],["tag","v1.2.3",true],["tag","v1.2.3-alpha.4",true],["tag","main",false],["commit","AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",false],["local-retention",0,false],["local-retention",false,true],["stable-version","1.2.3-alpha.4",false],["stable-version","1.2.3",true],["exact-names",["_chrono_pins_sha256","_chrono_request_sha256","chrono-diagnostics"],true],["exact-names",["chrono-diagnostics"],false],["stable-names",["_chrono_pins_sha256","_chrono_request_sha256","chrono-diagnostics","chrono-pr"],false],["trace",["\"ready\"","\"flush\""],false],["trace",["\"ready\"","\"flush\"","{\"finished\":[]}"],true]]"# };
}

verus! {

pub fn policy_inputs() -> (inputs: [&'static str; 46])
    ensures
        inputs[0]@ == host_projection!()@,
        inputs[18]@ == admission_projection!()@,
        inputs[19]@ == adoption_projection!()@,
        inputs[20]@ == adoption_examples!()@,
{
    [
        host_projection!(),
        include_str!("install.sh"),
        include_str!("host_decisions.py"),
        include_str!("host-policy/src/lib.rs"),
        include_str!("host-policy/build.rs"),
        include_str!("check-install-location.py"),
        include_str!("install-check/src/lib.rs"),
        include_str!("install-check/src/scope.rs"),
        include_str!("install-check/build.rs"),
        include_str!("archive-context/src/main.rs"),
        include_str!("archive-context.py"),
        include_str!("archive-context/build.rs"),
        include_str!("archive-context/src/lib.rs"),
        include_str!("archive-context/tests/trace.rs"),
        include_str!("archive-context/tests/contract.rs"),
        include_str!("../../.github/workflows/full-round.yml"),
        include_str!("../../message.py"),
        include_str!("../../check.py"),
        admission_projection!(),
        adoption_projection!(),
        adoption_examples!(),
        include_str!("../../.github/verify-template.py"),
        include_str!("../../.github/template-verifier/src/lib.rs"),
        include_str!("../../.github/template-verifier/src/render.rs"),
        include_str!("../../.github/template-verifier/src/diagnostics.rs"),
        include_str!("../../.github/template-verifier/build.rs"),
        include_str!("../../.github/roadmap.cjs"),
        include_str!("../../.github/workflows/issue-roadmap.yml"),
        include_str!("../install-tools.sh"),
        include_str!("../setup-maintenance.sh"),
        include_str!("../installer/fetch.sh"),
        include_str!("../../.github/workflows/template-adoption.yml"),
        include_str!("../../.github/workflows/pr-adoption.yml"),
        include_str!("pr-adoption.sh"),
        include_str!("pr-adoption/src/main.rs"),
        include_str!("pr-adoption/src/bin/adoption-test-command.rs"),
        include_str!("pr-adoption/tests/contract.rs"),
        include_str!("install-check/tests/command.rs"),
        include_str!("install-check/tests/python.rs"),
        include_str!("host-policy/tests/contract.rs"),
        include_str!("archive-context/tests/python.rs"),
        include_str!("check-native-pr.sh"),
        include_str!("archive-context/tests/deployed.rs"),
        include_str!("../../.github/workflows/native-adoption.yml"),
        include_str!("native.sh"),
        include_str!("../../.github/template-verifier/tests/python.rs"),
    ]
}

spec fn accepts(equal_or_matches: bool) -> bool {
    equal_or_matches
}

proof fn admission_outcome(equal_or_matches: bool)
    ensures admission_projection!()@[9 + bit(equal_or_matches)] ==
        if accepts(equal_or_matches) { 'a' } else { 'r' },
{
    reveal_strlit(admission_projection!());
}

// The comparison and match rules operate on observations of Git, Copier,
// TOML, YAML, the filesystem, and diagnostics replies. These tests of policy
// constants state the accepted external identities independently.
proof fn adoption_identities()
    ensures
        adoption_projection!()@.subrange(7, 48) == r##""gh:chrono-harness/chrono-harness-copier""##@,
        adoption_projection!()@.subrange(136, 147) == r##""CLAUDE.md""##@,
        adoption_projection!()@.subrange(328, 344) == "executable equal"@,
{
    reveal_strlit(adoption_projection!());
    reveal_strlit(r##""gh:chrono-harness/chrono-harness-copier""##);
    reveal_strlit(r##""CLAUDE.md""##);
    assert(adoption_projection!()@.subrange(7, 48) =~= r##""gh:chrono-harness/chrono-harness-copier""##@);
    assert(adoption_projection!()@.subrange(136, 147) =~= r##""CLAUDE.md""##@);
    reveal_strlit("executable equal");
    assert(adoption_projection!()@.subrange(328, 344) =~= "executable equal"@);
}

spec fn bit(value: bool) -> int { if value { 1 } else { 0 } }

spec fn is_space(c: char) -> bool {
    0x09 <= c as int <= 0x0d || 0x1c <= c as int <= 0x20 ||
    c as int == 0x85 || c as int == 0xa0 || c as int == 0x1680 ||
    0x2000 <= c as int <= 0x200a || c as int == 0x2028 || c as int == 0x2029 ||
    c as int == 0x202f || c as int == 0x205f || c as int == 0x3000
}

spec fn strips(input: Seq<char>, start: int, end: int, expected: Seq<char>) -> bool {
    &&& 0 <= start <= end <= input.len()
    &&& input.subrange(start, end) == expected
    &&& forall|i: int| 0 <= i < start || end <= i < input.len() ==> is_space(#[trigger] input[i])
    &&& expected.len() > 0 ==> !is_space(expected[0]) && !is_space(expected[expected.len() - 1])
}

proof fn business_cases() {
    reveal_strlit("  hello  ");
    reveal_strlit("hello");
    assert("  hello  "@.subrange(2, 7) =~= "hello"@);
    assert(strips("  hello  "@, 2, 7, "hello"@));
    reveal_strlit("\t\n");
    reveal_strlit("");
    assert("\t\n"@.subrange(2, 2) =~= ""@);
    assert(strips("\t\n"@, 2, 2, ""@));
    reveal_strlit("  hello world\n");
    reveal_strlit("hello world");
    assert("  hello world\n"@.subrange(2, 13) =~= "hello world"@);
    assert(strips("  hello world\n"@, 2, 13, "hello world"@));
    reveal_strlit("\u{1c}\u{200a}word\u{3000}");
    reveal_strlit("word");
    assert("\u{1c}\u{200a}word\u{3000}"@.subrange(2, 6) =~= "word"@);
    assert(strips("\u{1c}\u{200a}word\u{3000}"@, 2, 6, "word"@));
    reveal_strlit("\u{200b}word\u{200b}");
    assert("\u{200b}word\u{200b}"@.subrange(0, 6) =~= "\u{200b}word\u{200b}"@);
    assert(strips("\u{200b}word\u{200b}"@, 0, 6, "\u{200b}word\u{200b}"@));
}

spec fn projection() -> Seq<char> {
    host_projection!()@
}

proof fn reveal_projection()
    ensures
        projection().len() == 289,
        projection().subrange(0, 144) == "0009 000A 000B 000C 000D 001C 001D 001E 001F 0020 0085 00A0 1680 2000 2001 2002 2003 2004 2005 2006 2007 2008 2009 200A 2028 2029 202F 205F 3000"@,
        projection().subrange(145, 288) == r#"[["  hello  ","hello"],["\t\n",""],["  hello world\n","hello world"],["\u001c\u200aword\u3000","word"],["\u200bword\u200b","\u200bword\u200b"]]"#@,
        forall|index: int|
            index == 144 || index == 288
            ==> #[trigger] projection()[index] == '\n',
{
    reveal_strlit(host_projection!());
    reveal_strlit("0009 000A 000B 000C 000D 001C 001D 001E 001F 0020 0085 00A0 1680 2000 2001 2002 2003 2004 2005 2006 2007 2008 2009 200A 2028 2029 202F 205F 3000");
    reveal_strlit(r#"[["  hello  ","hello"],["\t\n",""],["  hello world\n","hello world"],["\u001c\u200aword\u3000","word"],["\u200bword\u200b","\u200bword\u200b"]]"#);
    assert(projection().subrange(0, 144) =~= "0009 000A 000B 000C 000D 001C 001D 001E 001F 0020 0085 00A0 1680 2000 2001 2002 2003 2004 2005 2006 2007 2008 2009 200A 2028 2029 202F 205F 3000"@);
    assert(projection().subrange(145, 288) =~= r#"[["  hello  ","hello"],["\t\n",""],["  hello world\n","hello world"],["\u001c\u200aword\u3000","word"],["\u200bword\u200b","\u200bword\u200b"]]"#@);
}

}
