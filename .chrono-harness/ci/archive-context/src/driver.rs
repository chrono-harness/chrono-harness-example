//! Run validation and publication in the original command's observable order.
use vstd::prelude::*;

verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { Schema, Operation, Base, Candidate, Tip, WriteContext, PublishName, PrintDigest }

pub open spec fn order() -> Seq<Stage> {
    seq![Stage::Schema, Stage::Operation, Stage::Base, Stage::Candidate, Stage::Tip,
         Stage::WriteContext, Stage::PublishName, Stage::PrintDigest]
}

pub open spec fn failure<E>(result: Result<(), E>) -> Option<E> {
    match result { Ok(_) => None, Err(e) => Some(e) }
}

/// The adapter performs one real operation per call. Its result and the attempted
/// stage form the observation at the interpreter/filesystem boundary.
pub trait Archive {
    type Error;
    spec fn observations(&self) -> Seq<(Stage, Option<Self::Error>)>;

    fn attempt(&mut self, stage: Stage) -> (outcome: Result<(), Self::Error>)
        ensures final(self).observations()
            == old(self).observations().push((stage, failure(outcome)));
}

pub fn run_archive<A: Archive>(host: &mut A) -> (outcome: Result<(), A::Error>)
    ensures
        final(host).observations().take(old(host).observations().len() as int) == old(host).observations(),
        1 <= final(host).observations().len() - old(host).observations().len() <= 8,
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len()
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).0 == order()[i],
        forall|i: int| 0 <= i < final(host).observations().len() - old(host).observations().len() - 1
            ==> (#[trigger] final(host).observations()[old(host).observations().len() + i]).1.is_none(),
        final(host).observations().last().1 == failure(outcome),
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
            host.observations().take(initial.len() as int) == initial,
            stages@ == order(), stages.len() == 8, i <= 8,
            host.observations().len() == initial.len() + i,
            forall|j: int| 0 <= j < i ==>
                (#[trigger] host.observations()[initial.len() + j]) == (order()[j], None),
        decreases 8 - i,
    {
        let ghost before = host.observations();
        let result = host.attempt(stages[i]);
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
    assert(host.observations()[initial.len() as int + 7] == (order()[7], None));
    Ok(())
}

pub fn dispatch<T, S, O, B, C, V, W, P, D>(
    stage: Stage, schema: S, operation: O, base: B, candidate: C,
    tip: V, write: W, publish: P, digest: D,
) -> (out: T)
    where S: FnOnce() -> T, O: FnOnce() -> T, B: FnOnce() -> T, C: FnOnce() -> T,
          V: FnOnce() -> T, W: FnOnce() -> T, P: FnOnce() -> T, D: FnOnce() -> T,
    requires schema.requires(()), operation.requires(()), base.requires(()),
        candidate.requires(()), tip.requires(()), write.requires(()),
        publish.requires(()), digest.requires(()),
    ensures match stage {
        Stage::Schema => schema.ensures((), out),
        Stage::Operation => operation.ensures((), out),
        Stage::Base => base.ensures((), out),
        Stage::Candidate => candidate.ensures((), out),
        Stage::Tip => tip.ensures((), out),
        Stage::WriteContext => write.ensures((), out),
        Stage::PublishName => publish.ensures((), out),
        Stage::PrintDigest => digest.ensures((), out),
    },
{
    match stage {
        Stage::Schema => schema(),
        Stage::Operation => operation(),
        Stage::Base => base(),
        Stage::Candidate => candidate(),
        Stage::Tip => tip(),
        Stage::WriteContext => write(),
        Stage::PublishName => publish(),
        Stage::PrintDigest => digest(),
    }
}

/// Once __enter__ succeeds, close on both paths. If closing fails, its
/// exception supersedes the publication error (chained by the Python adapter).
pub fn close_output<E, C, F>(published: Result<(), E>, close: C, fail: F)
    -> (out: Result<(), E>)
    where C: FnOnce() -> Result<(), E>, F: FnOnce(&E) -> Result<(), E>,
    requires close.requires(()), forall|e: &E| fail.requires((e,)),
    ensures match published {
        Ok(()) => close.ensures((), out),
        Err(error) => exists|closed: Result<(), E>| #[trigger] fail.ensures((&error,), closed)
            && out == match closed { Ok(()) => Err(error), Err(replacement) => Err(replacement) },
    },
{
    match published {
        Ok(()) => close(),
        Err(error) => {
            fail(&error)?;
            Err(error)
        },
    }
}

pub fn report<E, D, F: FnOnce(E) -> Result<(), D>>(result: Result<(), E>, display: F)
    -> (out: Result<u8, D>)
    requires match result { Err(e) => display.requires((e,)), Ok(()) => true },
    ensures match result {
        Ok(()) => out == Ok(0u8),
        Err(e) => exists|shown: Result<(), D>| #[trigger] display.ensures((e,), shown)
            && out == match shown { Ok(()) => Ok(1u8), Err(other) => Err(other) },
    },
{
    match result {
        Ok(()) => Ok(0),
        Err(e) => { display(e)?; Ok(1) },
    }
}
}
