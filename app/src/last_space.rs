//! Which space each app was last used in, so an unpinned app with no windows
//! shows in that space only (instead of in every space).
//!
//! An app's windows say where it lives; coming to the front says where it
//! was used. Kept in `state.json` as `last_space` (bundle id → space index).

use std::collections::HashMap;

use rift_client::WorkspaceData;
use serde_json::Value;

const KEY: &str = "last_space";

thread_local! {
    /// The one record, shared by whoever reads or notes it.
    static SHARED: std::cell::RefCell<Option<LastSpace>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` on the shared record (loaded the first time).
pub fn with<R>(f: impl FnOnce(&mut LastSpace) -> R) -> R {
    SHARED.with_borrow_mut(|s| f(s.get_or_insert_with(LastSpace::load)))
}

#[derive(Default)]
pub struct LastSpace {
    spaces: HashMap<String, usize>,
}

impl LastSpace {
    pub fn load() -> Self {
        let spaces = crate::state::get(KEY)
            .and_then(|v| v.as_object().cloned())
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k, v.as_u64()? as usize)))
            .collect();
        LastSpace { spaces }
    }

    fn save(&self) {
        let map = self.spaces.iter().map(|(k, v)| (k.clone(), Value::from(*v as u64))).collect();
        crate::state::set(KEY, Value::Object(map));
    }

    /// Notes where apps are now: each app's windows, and the app in front
    /// (in the space shown). Saves when anything moved.
    pub fn observe(&mut self, workspaces: &[WorkspaceData], front: Option<&str>) {
        if self.noted(workspaces, front) {
            self.save();
        }
    }

    fn noted(&mut self, workspaces: &[WorkspaceData], front: Option<&str>) -> bool {
        let mut changed = false;
        let mut note = |bundle: &str, index: usize| {
            if self.spaces.get(bundle) != Some(&index) {
                self.spaces.insert(bundle.to_string(), index);
                changed = true;
            }
        };
        // The app in front counts for the space shown; its windows elsewhere
        // don't move it away from there.
        let active = workspaces.iter().find(|w| w.is_active).map(|w| w.index);
        for w in workspaces {
            for x in &w.windows {
                if let Some(b) = x.bundle_id.as_deref()
                    && Some(b) != front
                {
                    note(b, w.index);
                }
            }
        }
        if let (Some(front), Some(active)) = (front, active) {
            note(front, active);
        }
        changed
    }

    /// Whether a windowless app belongs in the space `active`. One never seen
    /// before is placed there now.
    pub fn here(&mut self, bundle: &str, active: usize) -> bool {
        match self.spaces.get(bundle) {
            Some(i) => *i == active,
            None => {
                self.spaces.insert(bundle.to_string(), active);
                self.save();
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spaces(active: usize, windows: &[(usize, &str)]) -> Vec<WorkspaceData> {
        (0..3)
            .map(|i| {
                let ws: Vec<_> = windows
                    .iter()
                    .filter(|(s, _)| *s == i)
                    .enumerate()
                    .map(|(n, (_, b))| json!({"id": {"pid": 1, "idx": n + 1}, "app_name": b, "bundle_id": b, "title": "", "frame": {"origin": {"x": 0, "y": 0}, "size": {"width": 1, "height": 1}}, "is_floating": false, "is_focused": false, "window_server_id": null, "externally_managed": false, "layout_position": null}))
                    .collect();
                serde_json::from_value(json!({"id": format!("w{i}"), "index": i, "name": format!("S{i}"), "is_active": i == active, "is_focused": false, "window_count": ws.len(), "windows": ws, "layout_mode": "stack", "display_uuid": null})).unwrap()
            })
            .collect()
    }

    #[test]
    fn windows_and_the_front_app_say_where() {
        let mut l = LastSpace::default();
        assert!(l.noted(&spaces(0, &[(2, "music")]), None));
        assert_eq!(l.spaces["music"], 2);
        // Music's window closed while it's in front in space 1.
        l.noted(&spaces(1, &[]), Some("music"));
        assert_eq!(l.spaces["music"], 1);
        // Nothing moved: nothing to save.
        assert!(!l.noted(&spaces(1, &[]), Some("music")));
    }

    #[test]
    fn windowless_apps_stay_in_their_space() {
        let mut l = LastSpace::default();
        l.noted(&spaces(1, &[]), Some("music"));
        assert!(l.spaces.contains_key("music"));
        assert!(!l.spaces.get("music").is_some_and(|i| *i == 0));
        assert_eq!(l.spaces["music"], 1);
    }
}
