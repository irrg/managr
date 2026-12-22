//! Which space each app was last used in, so an unpinned app with no windows
//! shows in that space only (instead of in every space).
//!
//! An app's windows say where it lives; coming to the front says where it
//! was used. Kept in `state.json` as `last_space` (bundle id → space index).
//! What's where comes from the spaces provider: the space a mod shares
//! under `spaces.current` (the spaces mod, today). Without one, nothing
//! is noted.

use std::collections::HashMap;

use serde_json::Value;

const KEY: &str = "last_space";

/// The key a spaces provider shares the space shown under (mods/README.md).
pub const SHARED_KEY: &str = "spaces.current";
/// A shared space older than this (ms) is its mod gone quiet: ignored, as
/// the rail's "here" ignores it (STALE_MS in mods/apps/apps.js).
const STALE_MS: f64 = 3000.;

/// The space shown and the apps with windows there, as a provider shares it.
#[derive(Debug, PartialEq)]
pub struct Here {
    pub index: usize,
    pub apps: Vec<String>,
}

impl Here {
    /// Reads a shared `spaces.current` (`now_ms` as JS's Date.now()); None
    /// when it isn't one, or is stale.
    pub fn from_shared(v: &Value, now_ms: f64) -> Option<Here> {
        let index = v.get("index")?.as_u64()? as usize;
        if let Some(at) = v.get("at").and_then(|a| a.as_f64())
            && now_ms - at > STALE_MS
        {
            return None;
        }
        let apps = v.get("apps").and_then(|a| a.as_array()).into_iter().flatten().filter_map(|b| b.as_str().map(String::from)).collect();
        Some(Here { index, apps })
    }

    /// The provider's space now, if one shares it.
    pub fn now() -> Option<Here> {
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.).unwrap_or(0.);
        Here::from_shared(&crate::mods::shared(SHARED_KEY)?, now_ms)
    }
}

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

    /// Notes where apps are now: the apps with windows in the space shown,
    /// and the app in front. Saves when anything moved.
    pub fn observe(&mut self, here: &Here, front: Option<&str>) {
        if self.noted(here, front) {
            self.save();
        }
    }

    fn noted(&mut self, here: &Here, front: Option<&str>) -> bool {
        let mut changed = false;
        let mut note = |bundle: &str, index: usize| {
            if self.spaces.get(bundle) != Some(&index) {
                self.spaces.insert(bundle.to_string(), index);
                changed = true;
            }
        };
        for b in &here.apps {
            note(b, here.index);
        }
        if let Some(front) = front {
            note(front, here.index);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn here(index: usize, apps: &[&str]) -> Here {
        Here { index, apps: apps.iter().map(|a| a.to_string()).collect() }
    }

    #[test]
    fn windows_and_the_front_app_say_where() {
        let mut l = LastSpace::default();
        assert!(l.noted(&here(2, &["music"]), None));
        assert_eq!(l.spaces["music"], 2);
        // Music's window closed while it's in front in space 1.
        l.noted(&here(1, &[]), Some("music"));
        assert_eq!(l.spaces["music"], 1);
        // Nothing moved: nothing to save.
        assert!(!l.noted(&here(1, &[]), Some("music")));
    }

    #[test]
    fn windowless_apps_stay_in_their_space() {
        let mut l = LastSpace::default();
        l.noted(&here(1, &[]), Some("music"));
        assert_eq!(l.spaces["music"], 1);
        // Shown elsewhere without windows there, it stays.
        l.noted(&here(0, &["safari"]), None);
        assert_eq!(l.spaces["music"], 1);
        assert_eq!(l.spaces["safari"], 0);
    }

    #[test]
    fn reads_what_the_spaces_mod_shares() {
        let v = json!({ "index": 1, "name": "Web", "apps": ["a", 3, "b"], "windows": [7], "elsewhere": [], "at": 10_000.0 });
        assert_eq!(Here::from_shared(&v, 11_000.), Some(here(1, &["a", "b"])));
        // Gone quiet.
        assert_eq!(Here::from_shared(&v, 13_001.), None);
        // No `at`: live; no index: not a space.
        assert_eq!(Here::from_shared(&json!({ "index": 0 }), 1e15), Some(here(0, &[])));
        assert_eq!(Here::from_shared(&json!({ "apps": ["a"] }), 0.), None);
    }
}
