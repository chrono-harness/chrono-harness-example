//! Run validation and publication in the original command's observable order.
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { Schema, Operation, Base, Candidate, Tip, WriteContext, PublishName, PrintDigest }

pub open spec fn order() -> Seq<Stage> {
    seq![Stage::Schema, Stage::Operation, Stage::Base, Stage::Candidate, Stage::Tip,
         Stage::WriteContext, Stage::PublishName, Stage::PrintDigest]
}

/// The adapter performs one real operation per call. Its result and the attempted
/// stage form the observation at the interpreter/filesystem boundary.
pub trait Archive {
    type Error;
    spec fn observations(&self) -> Seq<(Stage, bool)>;

    fn attempt(&mut self, stage: Stage) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((stage, outcome.is_ok()));
}

pub fn run_archive<A: Archive>(host: &mut A) -> (outcome: Result<(), A::Error>)
    ensures
        1 <= final(host).observations().len() - old(host).observations().len() <= 8,
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len()
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).0 == order()[i],
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len() - 1
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).1,
        final(host).observations().last().1 == outcome.is_ok(),
        outcome.is_ok() ==> final(host).observations().len() == old(host).observations().len() + 8,
{
    let stages = [Stage::Schema, Stage::Operation, Stage::Base, Stage::Candidate, Stage::Tip,
                  Stage::WriteContext, Stage::PublishName, Stage::PrintDigest];
    assert(stages@ =~= order());
    let ghost initial = host.observations();
    let mut i = 0usize;
    while i < stages.len()
        invariant
            initial == old(host).observations(),
            stages@ == order(), stages.len() == 8, i <= 8,
            host.observations().len() == initial.len() + i,
            forall|j: int| 0 <= j < i ==>
                (#[trigger] host.observations()[initial.len() + j]) == (order()[j], true),
        decreases 8 - i,
    {
        let ghost before = host.observations();
        if let Err(error) = host.attempt(stages[i]) {
            assert(host.observations() == before.push((order()[i as int], false)));
            assert forall|j: int| 0 <= j <= i implies
                (#[trigger] host.observations()[initial.len() + j]).0 == order()[j] by {
                if j < i { assert(before[initial.len() + j] == (order()[j], true)); }
            }
            return Err(error);
        }
        i += 1;
    }
    assert(host.observations()[initial.len() as int + 7] == (order()[7], true));
    Ok(())
}
}
