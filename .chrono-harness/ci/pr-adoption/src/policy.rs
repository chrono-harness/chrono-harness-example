//! Decisions used by the installed-client smoke test on both hosted platforms.
use vstd::prelude::*;

#[derive(Clone, Copy)]
pub enum Platform {
    Linux,
    Mac,
    Unsupported,
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    (result is Linux) == (linux && x64),
    (result is Mac) == (!(linux && x64) && mac && arm64),
    (result is Unsupported) == (!(linux && x64) && !(mac && arm64))))]
pub fn platform(linux: bool, mac: bool, x64: bool, arm64: bool) -> Platform {
    if linux && x64 {
        Platform::Linux
    } else if mac && arm64 {
        Platform::Mac
    } else {
        Platform::Unsupported
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures result == if consumer != 0 { consumer } else { producer }))]
pub fn pipe_status(producer: u8, consumer: u8) -> u8 {
    if consumer != 0 { consumer } else { producer }
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures result == if first_is_zero { 49u8 } else { 48u8 }))]
pub fn stale_prefix(first_is_zero: bool) -> u8 {
    if first_is_zero { 49 } else { 48 }
}

verus! {
pub fn check(status: u8) -> (result: Result<(), u8>)
    ensures result == if status == 0 { Ok(()) } else { Err(status) },
{
    if status == 0 { Ok(()) } else { Err(status) }
}

/// Shell command substitution strips the entire trailing LF run, and only that run.
pub open spec fn trimmed(before: Seq<u8>, after: Seq<u8>) -> bool {
    &&& after.len() <= before.len()
    &&& after == before.take(after.len() as int)
    &&& after.len() == 0 || after.last() != 10
    &&& forall|j: int| after.len() <= j < before.len() ==> before[j] == 10
}

pub fn substitution(input: Vec<u8>) -> (out: Vec<u8>)
    ensures trimmed(input@, out@),
{
    let mut data = input;
    while data.len() > 0
        invariant
            data.len() <= input@.len(),
            data@ == input@.take(data.len() as int),
            forall|j: int| data.len() <= j < input@.len() ==> input@[j] == 10,
        decreases data.len(),
    {
        let last = data.len() - 1;
        if data[last] != 10 {
            assert(data@.last() == data@[last as int]);
            return data;
        }
        assert(input@[last as int] == 10);
        data.pop();
        assert(data@ =~= input@.take(data.len() as int));
    }
    data
}

/// Recreate a shell here-string from a substituted command result.
pub fn document(data: Vec<u8>) -> (out: Vec<u8>)
    ensures out.len() >= 1, out@.last() == 10, trimmed(data@, out@.drop_last()),
{
    let mut text = substitution(data);
    let ghost prefix = text@;
    text.push(10);
    assert(text@.drop_last() =~= prefix);
    text
}

/// Bind the installed component's observed digest to the platform recipe.
pub fn digest_matches(observed: &[u8], expected: &[u8]) -> (matched: bool)
    ensures matched == (observed@ == expected@),
{
    if observed.len() != expected.len() { return false; }
    let mut i = 0;
    while i < observed.len()
        invariant i <= observed.len(), observed.len() == expected.len(),
            forall|j: int| 0 <= j < i ==> observed@[j] == expected@[j],
        decreases observed.len() - i,
    {
        if observed[i] != expected[i] { return false; }
        i += 1;
    }
    assert(observed@ =~= expected@);
    true
}
}
