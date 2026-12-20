//! Admission of the recorded mise invocations, in the order the installer ran them.
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (count == (if rust { 2usize } else { 1usize })
        && first_is_rust == rust && batch_has_verus)
))]
pub fn installation_order(
    rust: bool,
    count: usize,
    first_is_rust: bool,
    batch_has_verus: bool,
) -> bool {
    count == (if rust { 2 } else { 1 }) && first_is_rust == rust && batch_has_verus
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (status == 2 && !inside_created && !installed)
))]
pub fn storage_rejected(status: i64, inside_created: bool, installed: bool) -> bool {
    status == 2 && !inside_created && !installed
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (status == 6 && asset_matched && !stage_remains)
))]
pub fn download_failed(status: i64, asset_matched: bool, stage_remains: bool) -> bool {
    status == 6 && asset_matched && !stage_remains
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires error.requires(()),
    ensures match out {
        Ok(()) => accepted,
        Err(e) => !accepted && error.ensures((), e),
    },
))]
pub fn check<E, F: FnOnce() -> E>(accepted: bool, error: F) -> Result<(), E> {
    if accepted { Ok(()) } else { Err(error()) }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires mismatch.requires((observed, expected)),
    ensures match out {
        Ok(()) => observed == expected,
        Err(e) => observed != expected && mismatch.ensures((observed, expected), e),
    },
))]
pub fn require_status<E>(
    observed: i64,
    expected: i64,
    mismatch: impl FnOnce(i64, i64) -> E,
) -> Result<(), E> {
    if observed == expected {
        Ok(())
    } else {
        Err(mismatch(observed, expected))
    }
}

// Negative signal numbers follow Python subprocess.returncode.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures match code {
        Some(n) => out == Some(n as i64),
        None => match signal {
            Some(n) => out == Some((-(n as int)) as i64),
            None => out == None,
        },
    },
))]
pub fn termination(code: Option<i32>, signal: Option<i32>) -> Option<i64> {
    match code {
        Some(n) => Some(n as i64),
        None => match signal {
            Some(n) => Some(-(n as i64)),
            None => None,
        },
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires status.requires((0i64,)), data.requires(()), link.requires(()), internal.requires(()),
    ensures exists|exit: Result<(), E>| #[trigger] status.ensures((0i64,), exit) && match exit {
        Err(e) => out == Err(e),
        Ok(()) => exists|location: Result<(), E>| #[trigger] data.ensures((), location) && match location {
            Err(e) => out == Err(e),
            Ok(()) => exists|target: Result<(), E>| #[trigger] link.ensures((), target) && match target {
                Err(e) => out == Err(e),
                Ok(()) => internal.ensures((), out),
            },
        },
    },
))]
pub fn external_storage<E>(
    status: impl FnOnce(i64) -> Result<(), E>,
    data: impl FnOnce() -> Result<(), E>,
    link: impl FnOnce() -> Result<(), E>,
    internal: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    status(0)?;
    data()?;
    link()?;
    internal()
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires status.requires((1i64,)), diagnostic.requires(()), empty_log.requires(()),
    ensures exists|exit: Result<(), E>| #[trigger] status.ensures((1i64,), exit) && match exit {
        Err(e) => out == Err(e),
        Ok(()) => exists|message: Result<(), E>| #[trigger] diagnostic.ensures((), message) && match message {
            Err(e) => out == Err(e),
            Ok(()) => empty_log.ensures((), out),
        },
    },
))]
pub fn no_download<E>(
    status: impl FnOnce(i64) -> Result<(), E>,
    diagnostic: impl FnOnce() -> Result<(), E>,
    empty_log: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    status(1)?;
    diagnostic()?;
    empty_log()
}

/// Check failure paths before using a hosted install as the inode baseline.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires invalid.requires(()), occupied.requires(()), hosted.requires(()),
        forall|id: u64| flags.requires((id,)), local.requires(()), existing.requires(()),
    ensures exists|bad: Result<(), E>| #[trigger] invalid.ensures((), bad) && match bad {
        Err(e) => out == Err(e),
        Ok(()) => exists|directory: Result<(), E>| #[trigger] occupied.ensures((), directory) && match directory {
            Err(e) => out == Err(e),
            Ok(()) => exists|install: Result<u64, E>| #[trigger] hosted.ensures((), install) && match install {
                Err(e) => out == Err(e),
                Ok(id) => exists|checked: Result<(), E>| #[trigger] flags.ensures((id,), checked) && match checked {
                    Err(e) => out == Err(e),
                    Ok(()) => exists|stale: Result<(), E>| #[trigger] local.ensures((), stale) && match stale {
                        Err(e) => out == Err(e),
                        Ok(()) => existing.ensures((), out),
                    },
                },
            },
        },
    },
))]
pub fn scope_checks<E, I, O, H, F, L, X>(
    invalid: I,
    occupied: O,
    hosted: H,
    flags: F,
    local: L,
    existing: X,
) -> Result<(), E>
where
    I: FnOnce() -> Result<(), E>,
    O: FnOnce() -> Result<(), E>,
    H: FnOnce() -> Result<u64, E>,
    F: FnOnce(u64) -> Result<(), E>,
    L: FnOnce() -> Result<(), E>,
    X: FnOnce() -> Result<(), E>,
{
    invalid()?;
    occupied()?;
    let inode = hosted()?;
    flags(inode)?;
    local()?;
    existing()
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires body.requires(()), success.requires(()), forall|e: &E| failed.requires((e,)),
    ensures match entered {
        Err(e) => out == Err(e),
        Ok(()) => exists|reply: Result<(), E>| #[trigger] body.ensures((), reply)
            && match reply {
                Ok(()) => success.ensures((), out),
                Err(e) => exists|exited: Result<bool, E>| #[trigger] failed.ensures((&e,), exited)
                    && out == match exited {
                        Err(next) => Err(next),
                        Ok(true) => Ok(()),
                        Ok(false) => Err(e),
                    },
            },
    },
))]
pub fn subtest<E, B, S, F>(entered: Result<(), E>, body: B, success: S, failed: F) -> Result<(), E>
where
    B: FnOnce() -> Result<(), E>,
    S: FnOnce() -> Result<(), E>,
    F: FnOnce(&E) -> Result<bool, E>,
{
    entered?;
    match body() {
        Ok(()) => success(),
        Err(error) => {
            if failed(&error)? {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires accept.requires(()), reject.requires(()),
    ensures if expected { accept.ensures((), out) } else { reject.ensures((), out) },
))]
pub fn observe<T, A: FnOnce() -> T, R: FnOnce() -> T>(expected: bool, accept: A, reject: R) -> T {
    if expected { accept() } else { reject() }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires forall|error: &E| missing.requires((error,)),
    ensures match removal {
        Ok(()) => out == Ok(()),
        Err(error) => (missing.ensures((&error,), true) && out == Ok(()))
            || (missing.ensures((&error,), false) && out == Err(error)),
    },
))]
pub fn clear_recipe<E, F: FnOnce(&E) -> bool>(removal: Result<(), E>, missing: F) -> Result<(), E> {
    match removal {
        Ok(()) => Ok(()),
        Err(error) => {
            if missing(&error) {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires match job { Some(value) => hosted.requires((value,)), None => local.requires(()) },
    ensures match job { Some(value) => hosted.ensures((value,), out), None => local.ensures((), out) },
))]
pub fn environment<J, T, H: FnOnce(J) -> T, L: FnOnce() -> T>(
    job: Option<J>,
    hosted: H,
    local: L,
) -> T {
    match job {
        Some(value) => hosted(value),
        None => local(),
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out == (has_checksum && (underscore || alphanumeric)),
))]
pub fn staged_recipe(has_checksum: bool, underscore: bool, alphanumeric: bool) -> bool {
    has_checksum && (underscore || alphanumeric)
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out == if rust { 1usize } else { 0usize },
))]
pub fn batch_index(rust: bool) -> usize {
    if rust { 1 } else { 0 }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires forall|j: usize| j < count ==> step.requires((j,)),
    ensures match out {
        Ok(()) => forall|j: usize| j < count ==> step.ensures((j,), Ok(())),
        Err(e) => exists|i: usize| i < count && step.ensures((i,), Err(e))
            && forall|j: usize| j < i ==> step.ensures((j,), Ok(())),
    },
))]
pub fn each<E, F: Fn(usize) -> Result<(), E>>(count: usize, step: F) -> Result<(), E> {
    let mut i = 0;
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant i <= count,
            forall|j: usize| j < count ==> step.requires((j,)),
            forall|j: usize| j < i ==> step.ensures((j,), Ok(())),
        decreases count - i,
    ))]
    while i < count {
        step(i)?;
        i += 1;
    }
    Ok(())
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out == match entry {
        Ok(false) => Ok(()),
        Ok(true) => Err(Ok(true)),
        Err(e) => Err(Err(e)),
    },
))]
pub fn directory_step<E>(entry: Result<bool, E>) -> Result<(), Result<bool, E>> {
    match entry {
        Ok(false) => Ok(()),
        other => Err(other),
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out == match scan { Ok(()) => Ok(false), Err(outcome) => outcome },
))]
pub fn directory_result<E>(scan: Result<(), Result<bool, E>>) -> Result<bool, E> {
    match scan {
        Ok(()) => Ok(false),
        Err(outcome) => outcome,
    }
}
