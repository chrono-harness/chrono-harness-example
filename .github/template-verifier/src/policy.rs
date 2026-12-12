//! Accepted forms of the normalized roadmap pin and rejected installer result.
use vstd::prelude::*;

verus! {
pub fn one_pin(distinct_pins: usize) -> (accepted: bool)
    ensures accepted == (distinct_pins == 1),
{ distinct_pins == 1 }

pub fn checksum_rejected(status: i64, has_diagnostic: bool) -> (accepted: bool)
    ensures accepted == (status != 0 && has_diagnostic),
{ status != 0 && has_diagnostic }
}
