//! The order of the rail's unpinned apps ("this space"), which Sidestep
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

/// Sorts apps (by bundle id) by the saved order; unknown ones keep their
/// order after the known ones.
pub fn sort<T>(items: &mut Vec<T>, bundle: impl Fn(&T) -> Option<&str>, order: &[String]) {
    let rank = |t: &T| bundle(t).and_then(|b| order.iter().position(|o| o == b)).unwrap_or(usize::MAX);
    // A stable sort keeps the natural order among equals (the unknown ones).
    items.sort_by_key(|t| rank(t));
}

/// The saved order after dropping `bundle` at `index` among the apps shown
/// (`shown`, without the dragged one). Apps saved but not shown here keep
/// their places after them.
pub fn reordered(order: &[String], shown: &[String], bundle: &str, index: usize) -> Vec<String> {
    let mut front: Vec<String> = shown.iter().filter(|b| *b != bundle).cloned().collect();
    front.insert(index.min(front.len()), bundle.to_string());
    let rest: Vec<String> = order.iter().filter(|b| !front.contains(b)).cloned().collect();
    front.extend(rest);
    front
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(list: &[&str]) -> Vec<String> {
        list.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn known_apps_first_in_saved_order() {
        let mut apps = s(&["new", "b", "a", "other"]);
        sort(&mut apps, |x| Some(x.as_str()), &s(&["a", "b"]));
        assert_eq!(apps, s(&["a", "b", "new", "other"]));
    }

    #[test]
    fn dropping_moves_an_app_and_keeps_the_rest() {
        // Shown here: a b c (d is saved, from another space).
        let order = reordered(&s(&["a", "b", "d"]), &s(&["a", "b", "c"]), "c", 0);
        assert_eq!(order, s(&["c", "a", "b", "d"]));
        let order = reordered(&order, &s(&["c", "a", "b"]), "c", 2);
        assert_eq!(order, s(&["a", "b", "c", "d"]));
    }
}
