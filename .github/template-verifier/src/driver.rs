//! Apply the six diagnostics installation checks in their public order.
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { Fixed, Rejected, Exact, Trace, Stable, Version }

pub open spec fn order() -> Seq<Stage> {
    seq![Stage::Fixed, Stage::Rejected, Stage::Exact, Stage::Trace, Stage::Stable, Stage::Version]
}

pub open spec fn failure<E>(result: Result<(), E>) -> Option<E> {
    match result { Ok(_) => None, Err(e) => Some(e) }
}

/// The adapter performs one real operation per call. Its result and the attempted
/// stage form the observation at the interpreter/filesystem boundary.
pub trait Installation {
    type Error;
    spec fn observations(&self) -> Seq<(Stage, Option<Self::Error>)>;

    fn fixed(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Fixed, failure(outcome)));

    fn rejected(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Rejected, failure(outcome)));

    fn exact(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Exact, failure(outcome)));

    fn trace(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Trace, failure(outcome)));

    fn stable(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Stable, failure(outcome)));

    fn version(&mut self) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((Stage::Version, failure(outcome)));
}

fn attempt<A: Installation>(host: &mut A, stage: Stage) -> (outcome: Result<(), A::Error>)
    ensures final(host).observations()
        == old(host).observations().push((stage, failure(outcome))),
{
    match stage {
        Stage::Fixed => host.fixed(),
        Stage::Rejected => host.rejected(),
        Stage::Exact => host.exact(),
        Stage::Trace => host.trace(),
        Stage::Stable => host.stable(),
        Stage::Version => host.version(),
    }
}

pub fn verify_installation<A: Installation>(host: &mut A) -> (outcome: Result<(), A::Error>)
    ensures
        final(host).observations().take(old(host).observations().len() as int) == old(host).observations(),
        1 <= final(host).observations().len() - old(host).observations().len() <= 6,
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len()
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).0 == order()[i],
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len() - 1
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).1.is_none(),
        final(host).observations().last().1 == failure(outcome),
        outcome.is_ok() ==> final(host).observations().len() == old(host).observations().len() + 6,
{
    let stages = [Stage::Fixed, Stage::Rejected, Stage::Exact, Stage::Trace, Stage::Stable, Stage::Version];
    assert(stages@ =~= order());
    let ghost initial = host.observations();
    let mut i = 0usize;
    while i < stages.len()
        invariant
            initial == old(host).observations(),
            host.observations().take(initial.len() as int) == initial,
            stages@ == order(), stages.len() == 6, i <= 6,
            host.observations().len() == initial.len() + i,
            forall|j: int| 0 <= j < i ==>
                (#[trigger] host.observations()[initial.len() + j]) == (order()[j], None),
        decreases 6 - i,
    {
        let ghost before = host.observations();
        let result = attempt(host, stages[i]);
        if let Err(error) = result {
            assert(host.observations() == before.push((order()[i as int], Some(error))));
            assert forall|j: int| 0 <= j <= i implies
                (#[trigger] host.observations()[initial.len() + j]).0 == order()[j] by {
                if j < i { assert(before[initial.len() + j] == (order()[j], None)); }
            }
            assert(host.observations().take(initial.len() as int) =~= initial);
            return Err(error);
        }
        assert(failure(result) == None);
        assert(host.observations() == before.push((order()[i as int], failure(result))));
        assert forall|j: int| 0 <= j <= i implies
            (#[trigger] host.observations()[initial.len() + j]) == (order()[j], None) by {
            if j < i { assert(before[initial.len() + j] == (order()[j], None)); }
        }
        assert(host.observations().take(initial.len() as int) =~= initial);
        i += 1;
    }
    assert(host.observations()[initial.len() as int + 5] == (order()[5], None));
    Ok(())
}
}
