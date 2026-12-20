use vstd::prelude::*;

#[cfg(not(verus_keep_ghost))]
// verus-boundary eafadf800b4d5c19935dd29b3dcae536e5593e39f31bd3007f620e06dd9079a3 SHA-256 library and UTF-8 conversion of verified ASCII digits.
pub(crate) fn context_sha256(raw: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest: [u8; 32] = Sha256::digest(raw).into();
    String::from_utf8(digest_hex(&digest)).expect("hexadecimal digits are ASCII")
}

verus! {
pub open spec fn lower_hex(n: int) -> int {
    if n < 10 { 48 + n } else { 87 + n }
}

fn digit(n: u8) -> (out: u8)
    requires n < 16,
    ensures out as int == lower_hex(n as int), out < 128,
{
    if n < 10 { 48 + n } else { 87 + n }
}

/// Two lowercase ASCII digits per byte, including leading zeros.
pub fn digest_hex(bytes: &[u8; 32]) -> (out: Vec<u8>)
    ensures
        out.len() == 64,
        forall|j: int| 0 <= j < 64 ==> out@[j] < 128,
        forall|i: int| 0 <= i < 32 ==>
            out@[2*i] as int == lower_hex(bytes@[i] as int / 16)
            && out@[2*i+1] as int == lower_hex(bytes@[i] as int % 16),
{
    let mut out = Vec::with_capacity(64);
    let mut i = 0;
    while i < 32
        invariant
            i <= 32, out.len() == 2*i,
            forall|j: int| 0 <= j < out.len() ==> out@[j] < 128,
            forall|k: int| 0 <= k < i ==>
                out@[2*k] as int == lower_hex(bytes@[k] as int / 16)
                && out@[2*k+1] as int == lower_hex(bytes@[k] as int % 16),
        decreases 32 - i,
    {
        out.push(digit(bytes[i] / 16));
        out.push(digit(bytes[i] % 16));
        i += 1;
    }
    out
}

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
