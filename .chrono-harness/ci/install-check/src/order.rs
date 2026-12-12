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
pub fn storage_rejected(status: i32, inside_created: bool, installed: bool) -> bool {
    status == 2 && !inside_created && !installed
}

#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures
    result == (status == 6 && asset_matched && !stage_remains)
))]
pub fn download_failed(status: i32, asset_matched: bool, stage_remains: bool) -> bool {
    status == 6 && asset_matched && !stage_remains
}
