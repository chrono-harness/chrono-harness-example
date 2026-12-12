use vstd::prelude::*;

#[cfg(not(verus_keep_ghost))]
pub(crate) fn context_sha256(raw: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;

    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(raw) {
        write!(hex, "{byte:02x}").expect("writing to a String succeeds");
    }
    hex
}

verus! {
pub fn valid_oid(bytes: &[u8]) -> (accepted: bool)
    ensures accepted == ((bytes.len() == 40 || bytes.len() == 64)
        && forall|i: int| 0 <= i < bytes.len() ==>
            (48 <= #[trigger] bytes@[i] <= 57 || 97 <= bytes@[i] <= 102)),
{
    if bytes.len() != 40 && bytes.len() != 64 { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(),
            forall|j: int| 0 <= j < i ==> (48 <= #[trigger] bytes@[j] <= 57 || 97 <= bytes@[j] <= 102),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        if !(48 <= b && b <= 57 || 97 <= b && b <= 102) { return false; }
        i += 1;
    }
    true
}

/// Schema, operation, base, candidate and tip are checked in this order.
/// The caller retains the diagnostic observed for each field.
pub fn first_invalid(passed: &[bool; 5]) -> (index: Option<usize>)
    ensures match index {
        Some(i) => i < 5 && !passed@[i as int]
            && forall|j: int| 0 <= j < i ==> passed@[j],
        None => forall|j: int| 0 <= j < 5 ==> passed@[j],
    },
{
    let mut i = 0usize;
    while i < 5
        invariant i <= 5, forall|j: int| 0 <= j < i ==> passed@[j],
        decreases 5 - i,
    {
        if !passed[i] { return Some(i); }
        i += 1;
    }
    None
}
}
