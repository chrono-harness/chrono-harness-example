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

    fn release(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Release, observed_code(outcome)));

    fn candidate(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Candidate, observed_code(outcome)));

    fn reminders(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Reminders, observed_code(outcome)));

    fn pull(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Pull, observed_code(outcome)));

    fn stale(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Stale, observed_code(outcome)));

    fn database(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Database, observed_code(outcome)));

    fn push_run(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::PushRun, observed_code(outcome)));

    fn pull_run(&mut self) -> (outcome: Result<(), u8>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::PullRun, observed_code(outcome)));
}

fn attempt<A: Adoption>(host: &mut A, step: Stage) -> (outcome: Result<(), u8>)
    ensures final(host).observations()
        == old(host).observations().push((step, observed_code(outcome))),
{
    match step {
        Stage::Release => host.release(),
        Stage::Candidate => host.candidate(),
        Stage::Reminders => host.reminders(),
        Stage::Pull => host.pull(),
        Stage::Stale => host.stale(),
        Stage::Database => host.database(),
        Stage::PushRun => host.push_run(),
        Stage::PullRun => host.pull_run(),
    }
}

pub fn run_checks<A: Adoption>(host: &mut A) -> (outcome: Result<(), u8>)
    ensures
        final(host).observations().take(old(host).observations().len() as int) == old(host).observations(),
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
            host.observations().take(initial.len() as int) == initial,
            stages@ == order(), stages.len() == 8, i <= 8,
            host.observations().len() == initial.len() + i,
            forall|j: int| 0 <= j < i ==>
                (#[trigger] host.observations()[initial.len() + j]) == (order()[j], -1int),
        decreases 8 - i,
    {
        let ghost before = host.observations();
        let outcome = attempt(host, stages[i]);
        if let Err(error) = outcome {
            assert(host.observations() == before.push((order()[i as int], error as int)));
            assert forall|j: int| 0 <= j <= i implies
                (#[trigger] host.observations()[initial.len() + j]).0 == order()[j] by {
                if j < i { assert(before[initial.len() + j] == (order()[j], -1int)); }
            }
            assert(host.observations().take(initial.len() as int) =~= initial);
            return Err(error);
        }
        assert(observed_code(outcome) == -1int);
        assert(host.observations() == before.push((order()[i as int], -1int)));
        assert forall|j: int| 0 <= j <= i implies
            (#[trigger] host.observations()[initial.len() + j]) == (order()[j], -1int) by {
            if j < i { assert(before[initial.len() + j] == (order()[j], -1int)); }
        }
        assert(host.observations().take(initial.len() as int) =~= initial);
        i += 1;
    }
    assert(host.observations()[initial.len() as int + 7] == (order()[7], -1int));
    Ok(())
}
}
