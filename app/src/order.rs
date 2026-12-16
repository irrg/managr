//! The order of the rail's unpinned apps ("this space"), which Managr
//! keeps itself: Rift's window order shifts as windows come and go.
//!
//! One list of bundle ids for every space, in `state.json` as `order`. Apps
//! not in it yet go after the ones that are, in the order they came.

const KEY: &str = "order";

pub fn load() -> Vec<String> {
    crate::state::get_strings(KEY)
}

pub fn save(order: &[String]) {
    crate::state::set_strings(KEY, order);
}
