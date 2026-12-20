//! Accepted forms of the normalized roadmap pin and rejected installer result.
use vstd::prelude::*;

verus! {
pub fn one_pin(distinct_pins: usize) -> (accepted: bool)
    ensures accepted == (distinct_pins == 1),
{ distinct_pins == 1 }

pub fn checksum_rejected(status: i64, has_diagnostic: bool) -> (accepted: bool)
    ensures accepted == (status != 0 && has_diagnostic),
{ status != 0 && has_diagnostic }

pub fn optional<T, R, S: FnOnce(T) -> R, N: FnOnce() -> R>(
    value: Option<T>, some: S, none: N,
) -> (out: R)
    requires match value { Some(v) => some.requires((v,)), None => none.requires(()) },
    ensures match value { Some(v) => some.ensures((v,), out), None => none.ensures((), out) },
{
    match value { Some(v) => some(v), None => none() }
}

pub fn include<E, F: FnOnce() -> Result<(), E>>(selected: bool, add: F) -> (out: Result<(), E>)
    requires selected ==> add.requires(()),
    ensures if selected { add.ensures((), out) } else { out == Ok(()) },
{
    if selected { add() } else { Ok(()) }
}

pub fn pin<T, E, F: FnOnce() -> Result<T, E>, X: FnOnce() -> E>(
    count: usize, replace: F, invalid: X,
) -> (out: Result<T, E>)
    requires replace.requires(()), invalid.requires(()),
    ensures if count == 1 { replace.ensures((), out) }
            else { exists|e: E| invalid.ensures((), e) && out == Err(e) },
{
    if one_pin(count) { replace() } else { Err(invalid()) }
}

pub fn tag_pair<E, S: FnOnce(usize) -> E, L: FnOnce() -> E>(
    count: usize, short: S, long: L,
) -> (out: Result<(), E>)
    requires short.requires((count,)), long.requires(()),
    ensures match out {
        Ok(()) => count == 2,
        Err(e) => (count < 2 && short.ensures((count,), e)) || (count > 2 && long.ensures((), e)),
    },
{
    if count < 2 { Err(short(count)) } else if count > 2 { Err(long()) } else { Ok(()) }
}

pub fn reject_checksum<E, F: FnOnce() -> Result<bool, E>, X: FnOnce() -> Result<E, E>>(
    status: i64, mismatch: F, error: X,
) -> (out: Result<(), E>)
    requires mismatch.requires(()), error.requires(()),
    ensures match out {
        Ok(()) => status != 0 && mismatch.ensures((), Ok(true)),
        Err(e) => (status != 0 && mismatch.ensures((), Err(e))) ||
            ((status == 0 || mismatch.ensures((), Ok(false))) &&
             (error.ensures((), Ok(e)) || error.ensures((), Err(e)))),
    },
{
    let matched = status != 0 && mismatch()?;
    if checksum_rejected(status, matched) { Ok(()) } else { Err(error()?) }
}

pub fn verify_render<E, F: FnOnce() -> Result<(), E>, C: FnOnce() -> Result<(), E>>(
    files: F, config: C,
) -> (out: Result<(), E>)
    requires files.requires(()), config.requires(()),
    ensures (out.is_err() && files.ensures((), out)) ||
        (files.ensures((), Ok(())) && config.ensures((), out)),
{
    files()?;
    config()
}


pub fn each<T: Copy, E, F: Fn(T) -> Result<(), E>>(items: &[T], step: F) -> (out: Result<(), E>)
    requires forall|item: T| step.requires((item,)),
    ensures match out {
        Ok(()) => forall|j: int| 0 <= j < items.len() ==> step.ensures((#[trigger] items@[j],), Ok(())),
        Err(e) => exists|i: int| 0 <= i < items.len() && step.ensures((#[trigger] items@[i],), Err(e))
            && forall|j: int| 0 <= j < i ==> step.ensures((#[trigger] items@[j],), Ok(())),
    },
{
    let mut i = 0usize;
    while i < items.len()
        invariant i <= items.len(),
            forall|item: T| step.requires((item,)),
            forall|j: int| 0 <= j < i ==> step.ensures((#[trigger] items@[j],), Ok(())),
        decreases items.len() - i,
    {
        step(items[i])?;
        i += 1;
    }
    Ok(())
}

}
