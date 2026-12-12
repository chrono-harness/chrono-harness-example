//! Execute the installed-client checks in order, retaining the first failing exit code.
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { Release, Candidate, Reminders, Pull, Stale, Database, PushRun, PullRun }

pub open spec fn order() -> Seq<Stage> {
    seq![Stage::Release, Stage::Candidate, Stage::Reminders, Stage::Pull, Stage::Stale,
         Stage::Database, Stage::PushRun, Stage::PullRun]
}

/// The adapter performs one real operation per call. Its result and the attempted
/// stage form the observation at the interpreter/filesystem boundary.
pub open spec fn observed_code(outcome: Result<(),u8>) -> int {
    match outcome { Ok(_) => -1int, Err(code) => code as int }
}

pub trait Adoption {
    spec fn observations(&self) -> Seq<(Stage, int)>;

    fn attempt(&mut self, stage: Stage) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((stage, observed_code(outcome)));
}

pub fn run_checks<A: Adoption>(host: &mut A) -> (outcome: Result<(), u8>)
    ensures
        1 <= final(host).observations().len() - old(host).observations().len() <= 8,
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len()
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).0 == order()[i],
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len() - 1
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).1 == -1,
        final(host).observations().last().1 == observed_code(outcome),
        outcome.is_ok() ==> final(host).observations().len() == old(host).observations().len() + 8,
{
    let stages = [Stage::Release, Stage::Candidate, Stage::Reminders, Stage::Pull, Stage::Stale,
                  Stage::Database, Stage::PushRun, Stage::PullRun];
    assert(stages@ =~= order());
    let ghost initial = host.observations();
    let mut i = 0usize;
    while i < stages.len()
        invariant
            initial == old(host).observations(),
            stages@ == order(), stages.len() == 8, i <= 8,
            host.observations().len() == initial.len() + i,
            forall|j: int| 0 <= j < i ==>
                (#[trigger] host.observations()[initial.len() + j]) == (order()[j], -1int),
        decreases 8 - i,
    {
        let ghost before = host.observations();
        let outcome = host.attempt(stages[i]);
        if let Err(error) = outcome {
            assert(host.observations() == before.push((order()[i as int], error as int)));
            assert forall|j: int| 0 <= j <= i implies
                (#[trigger] host.observations()[initial.len() + j]).0 == order()[j] by {
                if j < i { assert(before[initial.len() + j] == (order()[j], -1int)); }
            }
            return Err(error);
        }
        assert(observed_code(outcome) == -1int);
        assert(host.observations() == before.push((order()[i as int], -1int)));
        assert forall|j: int| 0 <= j <= i implies
            (#[trigger] host.observations()[initial.len() + j]) == (order()[j], -1int) by {
            if j < i { assert(before[initial.len() + j] == (order()[j], -1int)); }
        }
        i += 1;
    }
    assert(host.observations()[initial.len() as int + 7] == (order()[7], -1int));
    Ok(())
}
}
