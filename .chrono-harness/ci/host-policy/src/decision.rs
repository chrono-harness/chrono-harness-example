//! Opcodes in the host's adoption_projection table.
use vstd::prelude::*;

verus! {
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Predicate { Equal, LiteralFalse, Pattern, Json }

fn prefix(value: &[u8], word: &[u8]) -> (matches: bool)
    ensures matches == (word.len() <= value.len()
        && forall|i: int| 0 <= i < word.len() ==> #[trigger] value@[i] == word@[i]),
{
    if value.len() < word.len() { return false; }
    let mut index = 0;
    while index < word.len()
        invariant index <= word.len(), word.len() <= value.len(),
                  forall|i: int| 0 <= i < index ==> #[trigger] value@[i] == word@[i],
        decreases word.len() - index,
    {
        if value[index] != word[index] { return false; }
        index += 1;
    }
    true
}

pub open spec fn spells(value: Seq<u8>, word: Seq<u8>) -> bool {
    word.len() <= value.len()
        && forall|i: int| 0 <= i < word.len() ==> #[trigger] value[i] == word[i]
}

// These ASCII literals are the Python table opcodes "equal", "literal-false" and "pattern ".
pub open spec fn equal_word() -> Seq<u8> { seq![101, 113, 117, 97, 108] }
pub open spec fn false_word() -> Seq<u8> { seq![108, 105, 116, 101, 114, 97, 108, 45, 102, 97, 108, 115, 101] }
pub open spec fn pattern_word() -> Seq<u8> { seq![112, 97, 116, 116, 101, 114, 110, 32] }

pub fn predicate(value: &[u8]) -> (kind: Predicate)
    ensures
        kind == if value.len() == 5 && spells(value@, equal_word()) { Predicate::Equal }
            else if value.len() == 13 && spells(value@, false_word()) { Predicate::LiteralFalse }
            else if spells(value@, pattern_word()) { Predicate::Pattern } else { Predicate::Json },
{
    let equal: [u8; 5] = [101, 113, 117, 97, 108];
    let literal_false: [u8; 13] = [108, 105, 116, 101, 114, 97, 108, 45, 102, 97, 108, 115, 101];
    let pattern: [u8; 8] = [112, 97, 116, 116, 101, 114, 110, 32];
    assert(equal@ =~= equal_word());
    assert(literal_false@ =~= false_word());
    assert(pattern@ =~= pattern_word());
    if value.len() == 5 && prefix(value, &equal) { Predicate::Equal }
    else if value.len() == 13 && prefix(value, &literal_false) { Predicate::LiteralFalse }
    else if prefix(value, &pattern) { Predicate::Pattern }
    else { Predicate::Json }
}

pub fn admission_index(accepted: bool) -> (index: usize)
    ensures index == if accepted { 1usize } else { 0usize },
{ if accepted { 1 } else { 0 } }

pub fn check_rows<E, S, L>(count: usize, short: S, long: L) -> (out: Result<(), E>)
    where S: FnOnce(usize) -> E, L: FnOnce() -> E,
    requires short.requires((count,)), long.requires(()),
    ensures
        out.is_ok() == (count == 2),
        count < 2 ==> short.ensures((count,), out.unwrap_err()),
        count > 2 ==> long.ensures((), out.unwrap_err()),
{
    if count < 2 { Err(short(count)) }
    else if count > 2 { Err(long()) }
    else { Ok(()) }
}

/// A replacement in the cached rule dict can supply Python comparison hooks.
/// Stop on the first exception or match, just as for the original elif chain.
pub fn classify<E, S, Q, L, P>(exact: bool, string: S, equal: Q, literal: L, pattern: P)
    -> (out: Result<Predicate, E>)
    where S: FnOnce() -> Result<Predicate, E>, Q: FnOnce() -> Result<bool, E>,
          L: FnOnce() -> Result<bool, E>, P: FnOnce() -> Result<bool, E>,
    requires string.requires(()), equal.requires(()), literal.requires(()), pattern.requires(()),
    ensures if exact { string.ensures((), out) } else {
        exists|first: Result<bool, E>| #[trigger] equal.ensures((), first) && match first {
            Err(e) => out == Err(e),
            Ok(true) => out == Ok(Predicate::Equal),
            Ok(false) => exists|second: Result<bool, E>| #[trigger] literal.ensures((), second)
                && match second {
                    Err(e) => out == Err(e),
                    Ok(true) => out == Ok(Predicate::LiteralFalse),
                    Ok(false) => exists|third: Result<bool, E>| #[trigger] pattern.ensures((), third)
                        && out == match third {
                            Err(e) => Err(e),
                            Ok(true) => Ok(Predicate::Pattern),
                            Ok(false) => Ok(Predicate::Json),
                        },
                },
        }
    },
{
    if exact { return string(); }
    if equal()? { return Ok(Predicate::Equal); }
    if literal()? { return Ok(Predicate::LiteralFalse); }
    if pattern()? { return Ok(Predicate::Pattern); }
    Ok(Predicate::Json)
}

pub fn evaluate<T, Q, L, P, J>(op: Predicate, equal: Q, literal: L, pattern: P, json: J)
    -> (out: T)
    where Q: FnOnce() -> T, L: FnOnce() -> T, P: FnOnce() -> T, J: FnOnce() -> T,
    requires equal.requires(()), literal.requires(()), pattern.requires(()), json.requires(()),
    ensures match op {
        Predicate::Equal => equal.ensures((), out),
        Predicate::LiteralFalse => literal.ensures((), out),
        Predicate::Pattern => pattern.ensures((), out),
        Predicate::Json => json.ensures((), out),
    },
{
    match op {
        Predicate::Equal => equal(),
        Predicate::LiteralFalse => literal(),
        Predicate::Pattern => pattern(),
        Predicate::Json => json(),
    }
}

/// The mutable decision table, including its Python comparison, is authoritative.
pub fn admit<E, F, R>(accepted: bool, refused: F, rejection: R) -> (out: Result<(), E>)
    where F: FnOnce(bool) -> Result<bool, E>, R: FnOnce() -> E,
    requires refused.requires((accepted,)), rejection.requires(()),
    ensures exists|reply: Result<bool, E>| #[trigger] refused.ensures((accepted,), reply)
        && match reply {
            Err(e) => out == Err(e),
            Ok(false) => out == Ok(()),
            Ok(true) => out.is_err() && rejection.ensures((), out.unwrap_err()),
        },
{
    let index = admission_index(accepted);
    if refused(index != 0)? { Err(rejection()) } else { Ok(()) }
}

/// A Python split or splitlines iterator supplies a finite sequence of
/// observations. Each step consumes one item and converts it, or reports EOF.
pub trait Rows {
    type Error;

    spec fn pending(&self) -> Seq<Result<(), Self::Error>>;

    fn advance(&mut self) -> (item: Option<Result<(), Self::Error>>)
        ensures
            item == if old(self).pending().len() == 0 { None }
                else { Some(old(self).pending().first()) },
            final(self).pending() == if old(self).pending().len() == 0 { seq![] }
                else { old(self).pending().drop_first() };
}

pub fn fill<R: Rows>(rows: &mut R) -> (out: Result<(), R::Error>)
    ensures
        out.is_ok() ==> final(rows).pending().len() == 0
            && forall|i: int| 0 <= i < old(rows).pending().len()
                ==> (#[trigger] old(rows).pending()[i]).is_ok(),
        out.is_err() ==> exists|i: int| 0 <= i < old(rows).pending().len()
            && #[trigger] old(rows).pending()[i] == out
            && final(rows).pending() == old(rows).pending().skip(i + 1)
            && forall|j: int| 0 <= j < i ==> (#[trigger] old(rows).pending()[j]).is_ok(),
{
    let ghost start = rows.pending();
    let ghost mut index: int = 0;
    loop
        invariant
            start == old(rows).pending(),
            0 <= index <= start.len(),
            rows.pending() == start.skip(index),
            forall|i: int| 0 <= i < index ==> (#[trigger] start[i]).is_ok(),
        decreases rows.pending().len(),
    {
        let ghost before = rows.pending();
        match rows.advance() {
            None => { return Ok(()); },
            Some(result) => {
                assert(before.first() == start[index]);
                assert(rows.pending() =~= start.skip(index + 1));
                if let Err(e) = result {
                    assert(start[index] == Err(e));
                    return Err(e);
                }
                proof { index = index + 1; }
            },
        }
    }
}
}
