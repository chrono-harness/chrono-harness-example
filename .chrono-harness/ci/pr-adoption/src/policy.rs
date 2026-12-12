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
