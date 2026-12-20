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

/// Keep the first diagnosis in schema, operation, base, candidate, tip order.
pub fn endpoints<T, E>(
    schema: Result<(), E>, operation: Result<(), E>, base: Result<T, E>,
    candidate: Result<T, E>, tip: Result<(), E>,
) -> (out: Result<(T, T), E>)
    ensures out == match (schema, operation, base, candidate, tip) {
        (Err(e), _, _, _, _) => Err(e),
        (_, Err(e), _, _, _) => Err(e),
        (_, _, Err(e), _, _) => Err(e),
        (_, _, _, Err(e), _) => Err(e),
        (_, _, _, _, Err(e)) => Err(e),
        (Ok(()), Ok(()), Ok(b), Ok(c), Ok(())) => Ok((b, c)),
    },
{
    schema?;
    operation?;
    let pair = (base?, candidate?);
    tip?;
    Ok(pair)
}

pub fn require<T, E, F: FnOnce() -> E>(valid: bool, value: T, error: F)
    -> (out: Result<T, E>)
    requires error.requires(()),
    ensures if valid { out == Ok(value) }
        else { match out { Err(e) => error.ensures((), e), Ok(_) => false } },
{
    if valid { Ok(value) } else { Err(error()) }
}

/// Publish the name only after saving the exact input. Digest output is last.
pub fn publish<T, E, W, P, D>(fields: Result<(T, T), E>, save: W, name: P, digest: D)
    -> (out: Result<(), E>)
    where W: FnOnce() -> Result<(), E>, P: FnOnce(T, T) -> Result<(), E>,
          D: FnOnce() -> Result<(), E>,
    requires save.requires(()), digest.requires(()),
        match fields { Ok((b, c)) => name.requires((c, b)), Err(_) => true },
    ensures match fields {
        Err(e) => out == Err(e),
        Ok((base, candidate)) =>
            exists|saved: Result<(), E>| #[trigger] save.ensures((), saved) && match saved {
                Err(e) => out == Err(e),
                Ok(()) => exists|published: Result<(), E>|
                    #[trigger] name.ensures((candidate, base), published) && match published {
                        Err(e) => out == Err(e),
                        Ok(()) => digest.ensures((), out),
                    },
            },
    },
{
    let (base, candidate) = fields?;
    save()?;
    name(candidate, base)?;
    digest()
}

pub fn exit_code<E, F: FnOnce(E)>(result: Result<(), E>, report: F) -> (code: u8)
    requires result.is_err() ==> report.requires((result.unwrap_err(),)),
    ensures match result {
        Ok(()) => code == 0,
        Err(e) => code == 1 && report.ensures((e,), ()),
    },
{
    match result { Ok(()) => 0, Err(e) => { report(e); 1 } }
}

pub open spec fn starts(b: Seq<u8>, i: int, word: Seq<u8>) -> bool {
    0 <= i && i + word.len() <= b.len() && b.subrange(i, i + word.len()) == word
}

fn prefix(b: &[u8], i: usize, word: &[u8]) -> (hit: bool)
    requires i <= b.len(),
    ensures hit == starts(b@, i as int, word@),
{
    if word.len() > b.len() - i { return false; }
    let mut j = 0;
    while j < word.len()
        invariant
            i + word.len() <= b.len(), j <= word.len(),
            forall|k: int| 0 <= k < j ==> b@[i + k] == word@[k],
        decreases word.len() - j,
    {
        if b[i + j] != word[j] {
            assert(b@.subrange(i as int, i + word.len())[j as int] != word@[j as int]);
            return false;
        }
        j += 1;
    }
    assert(b@.subrange(i as int, i + word.len()) =~= word@);
    true
}

pub open spec fn special(b: Seq<u8>, i: int) -> int {
    if starts(b, i, seq![78, 97, 78]) { 3 }
    else if starts(b, i, seq![73, 110, 102, 105, 110, 105, 116, 121]) { 8 }
    else if starts(b, i, seq![45, 73, 110, 102, 105, 110, 105, 116, 121]) { 9 }
    else { 0 }
}

fn special_len(b: &[u8], i: usize) -> (n: usize)
    requires i < b.len(),
    ensures n == special(b@, i as int), i + n <= b.len(),
{
    let nan: [u8; 3] = [78, 97, 78];
    let pos: [u8; 8] = [73, 110, 102, 105, 110, 105, 116, 121];
    let neg: [u8; 9] = [45, 73, 110, 102, 105, 110, 105, 116, 121];
    assert(nan@ =~= seq![78u8, 97, 78]);
    assert(pos@ =~= seq![73u8, 110, 102, 105, 110, 105, 116, 121]);
    assert(neg@ =~= seq![45u8, 73, 110, 102, 105, 110, 105, 116, 121]);
    if prefix(b, i, &nan) { 3 }
    else if prefix(b, i, &pos) { 8 }
    else if prefix(b, i, &neg) { 9 }
    else { 0 }
}

/// Decode only outside strings. Escaped bytes inside a string cannot close it.
pub open spec fn normalized(b: Seq<u8>, i: int, quoted: bool, escaped: bool) -> Seq<u8>
    decreases b.len() - i,
{
    if i < 0 || i >= b.len() { seq![] }
    else if !quoted && special(b, i) > 0 {
        seq![110, 117, 108, 108] + normalized(b, i + special(b, i), false, false)
    } else {
        seq![b[i]] + normalized(b, i + 1,
            if !escaped && b[i] == 34 { !quoted } else { quoted },
            quoted && !escaped && b[i] == 92)
    }
}

fn append(out: &mut Vec<u8>, b: &[u8], start: usize, end: usize)
    requires start <= end <= b.len(),
    ensures final(out)@ == old(out)@ + b@.subrange(start as int, end as int),
{
    let mut j = start;
    while j < end
        invariant start <= j <= end <= b.len(),
            out@ == old(out)@ + b@.subrange(start as int, j as int),
        decreases end - j,
    {
        out.push(b[j]);
        assert(out@ =~= old(out)@ + b@.subrange(start as int, j + 1));
        j += 1;
    }
}

/// Keep the original slice when nothing needed replacement.
pub fn normalize(b: &[u8]) -> (result: Option<Vec<u8>>)
    ensures (match result { Some(v) => v@, None => b@ }) == normalized(b@, 0, false, false),
{
    let mut out: Vec<u8> = Vec::new();
    let mut last = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < b.len()
        invariant
            last <= i <= b.len(), out.len() == 0 ==> last == 0,
            escaped ==> quoted,
            out@ + b@.subrange(last as int, i as int)
                + normalized(b@, i as int, quoted, escaped) == normalized(b@, 0, false, false),
        decreases b.len() - i,
    {
        let n = if quoted { 0 } else { special_len(b, i) };
        let ghost chunk = b@.subrange(last as int, i as int);
        let ghost before = out@;
        if n > 0 {
            append(&mut out, b, last, i);
            out.push(110);
            out.push(117);
            out.push(108);
            out.push(108);
            assert(out@ =~= before + chunk + seq![110u8, 117, 108, 108]);
            i += n;
            last = i;
        } else {
            let byte = b[i];
            if !escaped && byte == 34 { quoted = !quoted; }
            escaped = quoted && !escaped && byte == 92;
            assert(b@.subrange(last as int, i + 1) =~= chunk + seq![byte]);
            i += 1;
        }
    }
    if out.len() == 0 {
        assert(b@.subrange(0, i as int) =~= b@);
        None
    } else {
        append(&mut out, b, last, i);
        Some(out)
    }
}


/// Rust parses schema numbers (including 2e0) to binary64. Only 2.0 matches.
pub fn schema_two(bits: Option<u64>) -> (accepted: bool)
    ensures accepted == (bits == Some(0x4000000000000000u64)),
{
    match bits { Some(value) => value == 0x4000000000000000u64, None => false }
}

pub fn string_field(raw: &[u8]) -> (yes: bool)
    ensures yes == (raw@.len() > 0 && raw@[0] == 34),
{
    raw.len() > 0 && raw[0] == 34
}

pub fn equal_bytes(observed: &[u8], expected: &[u8]) -> (yes: bool)
    ensures yes == (observed@ == expected@),
{
    if observed.len() != expected.len() { return false; }
    let yes = prefix(observed, 0, expected);
    assert(observed@.subrange(0, expected.len() as int) =~= observed@);
    yes
}

/// "validate.delta" in the decoded operation field.
pub fn delta(operation: &[u8]) -> (yes: bool)
    ensures yes == (operation@ == seq![118, 97, 108, 105, 100, 97, 116, 101, 46, 100, 101, 108, 116, 97]),
{
    let word: [u8; 14] = [118, 97, 108, 105, 100, 97, 116, 101, 46, 100, 101, 108, 116, 97];
    assert(word@ =~= seq![118u8, 97, 108, 105, 100, 97, 116, 101, 46, 100, 101, 108, 116, 97]);
    equal_bytes(operation, &word)
}
}
