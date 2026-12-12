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
}
