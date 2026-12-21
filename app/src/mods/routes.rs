//! Routes: which mod goes where, and the move of the old routes.json.

use super::*;

/// One route: which apps, and the mod for each place it names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    pub matches: Vec<String>,
    pub rail: Option<String>,
    pub popover: Option<String>,
}

impl Route {
    fn get(&self, place: Place) -> Option<&str> {
        match place {
            Place::Rail => self.rail.as_deref(),
            Place::Popover => self.popover.as_deref(),
        }
    }

    /// Whether it's for an app, by any of the app's names.
    pub fn is_for(&self, names: &[&str]) -> bool {
        self.matches.iter().any(|m| names.iter().any(|n| glob(m, n)))
    }
}

/// The routes, in order, from `routes.json`'s text.
pub fn parse_routes(text: &str) -> Vec<Route> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(text) else {
        eprintln!("managr: routes.json isn't a list");
        return Vec::new();
    };
    list.iter()
        .map(|r| {
            let matches = match &r["match"] {
                serde_json::Value::String(one) => vec![one.clone()],
                v => v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            };
            let place = |k: &str| r.get(k).and_then(|x| x.as_str()).map(String::from);
            Route { matches, rail: place("rail"), popover: place("popover") }
        })
        .collect()
}

/// The mod for an app in a place, from the first route that matches and
/// names that place. None for no mod (the icon; the window list).
pub fn pick(routes: &[Route], names: &[&str], place: Place) -> Option<String> {
    let chosen = routes.iter().find(|r| r.get(place).is_some() && r.is_for(names))?.get(place)?;
    (!matches!(chosen, "none" | "icon")).then(|| chosen.to_string())
}

/// `*` matches any run of characters; case doesn't matter.
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.to_lowercase(), text.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == t;
    }
    let mut rest = t.as_str();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(part) else { return false };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else { return false };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

/// A host's routes, from its settings (`routes`: a list of
/// `{ "match": [...], "mod": "music" }`, first match wins; "none" is the
/// place's default). The defaults are in the host's mod.json.
pub(super) fn host_routes(host: &str, place: Place) -> Vec<Route> {
    let schema = manifest(host).get("settings").cloned().unwrap_or_default();
    let values = crate::settings::values(host, &schema);
    let Some(list) = values.get("routes").and_then(|r| r.as_array()) else { return Vec::new() };
    list.iter()
        .filter_map(|r| {
            let matches: Vec<String> = match r.get("match")? {
                serde_json::Value::String(one) => vec![one.clone()],
                v => v.as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            };
            let chosen = r.get("mod").and_then(|m| m.as_str()).unwrap_or("none").to_string();
            let (rail, popover) = match place {
                Place::Rail => (Some(chosen), None),
                Place::Popover => (None, Some(chosen)),
            };
            Some(Route { matches, rail, popover })
        })
        .collect()
}

/// The rail's and popovers' routes, with switched-off mods left out (those
/// apps fall through to the routes below).
pub(super) fn routes() -> Vec<Route> {
    let mut list: Vec<Route> = host_routes("rail", Place::Rail).into_iter().chain(host_routes("popover", Place::Popover)).collect();
    let off = |m: &mut Option<String>| {
        if m.as_ref().is_some_and(|m| !is_enabled(m)) {
            *m = None;
        }
    };
    for r in list.iter_mut() {
        off(&mut r.rail);
        off(&mut r.popover);
    }
    list
}

/// Routes lived in ~/.config/managr/routes.json before mod spec 0.2: moved
/// into the rail's and popovers' settings once (yours first, then the
/// defaults), the file renamed routes.json.moved. Switched-off mods too.
pub fn migrate() {
    // Beside settings.json (in ~/.config/managr; a test's scratch folder).
    let old = crate::settings::path().with_file_name("routes.json");
    if let Ok(text) = std::fs::read_to_string(&old) {
        let mut moved = true;
        for (host, place) in [("rail", Place::Rail), ("popover", Place::Popover)] {
            if crate::settings::get(host, "routes").is_some() {
                continue;
            }
            let mut list: Vec<serde_json::Value> = parse_routes(&text)
                .into_iter()
                .filter_map(|r| r.get(place).map(|m| serde_json::json!({ "match": r.matches, "mod": if m == "icon" { "none" } else { m } })))
                .collect();
            let defaults = manifest(host).get("settings").and_then(|s| s.get("routes")).and_then(|r| r.get("default")).and_then(|d| d.as_array()).cloned().unwrap_or_default();
            list.extend(defaults);
            moved &= crate::settings::try_set(host, "routes", serde_json::Value::Array(list)).is_ok();
        }
        // The old file goes only once its routes are safely saved.
        if moved {
            let _ = std::fs::rename(&old, old.with_extension("json.moved"));
        }
    }
    let off = crate::state::get_strings(DISABLED);
    if !off.is_empty() && off.iter().all(|name| crate::settings::try_set(name, "enabled", serde_json::Value::Bool(false)).is_ok()) {
        crate::state::set(DISABLED, serde_json::Value::Null);
    }
}

/// The mod for an app in a place, by its bundle id: apps are always named
/// by bundle id in settings (names are ambiguous and localized). Several
/// names: any of them.
pub fn for_app(names: &[&str], place: Place) -> Option<String> {
    pick(&routes(), names, place)
}

/// A menu bar item's mod for `kind` ("icon": its face in the Menu Bar
/// band; "card": its card), from `routes` (the menubar block's: `{ match,
/// icon?, card? }`): the first route that matches any of the item's
/// names and names that kind, skipping switched-off mods. None for none
/// ("none", or no route), which leaves the item as the band draws it.
pub fn pick_item(routes: &[serde_json::Value], names: &[&str], kind: &str, enabled: impl Fn(&str) -> bool) -> Option<String> {
    let chosen = routes.iter().find_map(|r| {
        let m = r.get(kind)?.as_str()?;
        if m != "none" && !enabled(m) {
            return None;
        }
        let matches: Vec<&str> = match r.get("match")? {
            serde_json::Value::String(one) => vec![one.as_str()],
            v => v.as_array()?.iter().filter_map(|x| x.as_str()).collect(),
        };
        matches.iter().any(|p| names.iter().any(|n| glob(p, n))).then_some(m)
    })?;
    (chosen != "none").then(|| chosen.to_string())
}

/// The Menu Bar mod's route for an item, by its names (key, id, bundle id).
pub fn for_item(names: &[&str], kind: &str) -> Option<String> {
    let schema = manifest("menubar").get("settings").cloned().unwrap_or_default();
    let values = crate::settings::values("menubar", &schema);
    let list = values.get("routes").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    pick_item(&list, names, kind, is_enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_names() {
        assert!(glob("com.apple.Music", "com.apple.music"));
        assert!(glob("com.microsoft.*", "com.microsoft.VSCode"));
        assert!(glob("*Code*", "Visual Studio Code.app"));
        // "Code" is inside "Xcode": a match (case doesn't matter).
        assert!(glob("*Code*", "Xcode.app"));
        assert!(!glob("com.apple.*", "dev.herdr.app"));
    }

    #[test]
    fn routes_come_from_settings_and_skip_switched_off_mods() {
        // A one-string `match`, a route without `mod` (the default), and a
        // switched-off mod that the app falls through.
        let file = crate::settings::scratch(
            "routes",
            r#"{ "popover": { "routes": [
                { "match": "com.apple.Music", "mod": "music" },
                { "match": ["com.example.*"] },
                { "match": ["*"], "mod": "window" }
            ] } }"#,
        );
        assert_eq!(for_app(&["com.apple.Music"], Place::Popover).as_deref(), Some("music"));
        assert_eq!(for_app(&["com.example.app"], Place::Popover), None);
        assert_eq!(for_app(&["com.other.app"], Place::Popover).as_deref(), Some("window"));
        crate::settings::set("music", "enabled", serde_json::Value::Bool(false));
        assert_eq!(for_app(&["com.apple.Music"], Place::Popover).as_deref(), Some("window"));
        // Routes that aren't a list: no routes, so no mod.
        std::fs::write(&file, r#"{ "popover": { "routes": "music" } }"#).unwrap();
        assert_eq!(for_app(&["com.apple.Music"], Place::Popover), None);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn old_routes_and_switched_off_mods_move_into_settings() {
        let file = crate::settings::scratch("routes-move", "{}");
        let dir = file.parent().unwrap().to_path_buf();
        std::fs::write(dir.join("routes.json"), r#"[{ "match": ["com.example.app"], "rail": "music", "popover": "none" }]"#).unwrap();
        std::fs::write(dir.join("state.json"), r#"{ "disabled_mods": ["calendar"] }"#).unwrap();
        migrate();
        // Yours first, then the defaults (so Music and the rest keep theirs).
        let rail = crate::settings::get("rail", "routes").unwrap();
        assert_eq!(rail[0], serde_json::json!({ "match": ["com.example.app"], "mod": "music" }));
        assert!(rail.as_array().unwrap().len() > 1);
        let popover = crate::settings::get("popover", "routes").unwrap();
        assert_eq!(popover[0]["mod"], "none");
        assert!(!dir.join("routes.json").exists() && dir.join("routes.json.moved").exists());
        // Switched-off mods: now in their own blocks.
        assert!(!is_enabled("calendar"));
        assert!(crate::state::get_strings("disabled_mods").is_empty());
        // Run again: nothing more happens.
        migrate();
        assert_eq!(crate::settings::get("rail", "routes").unwrap(), rail);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn glob_edges() {
        // `*` alone matches anything, even nothing.
        assert!(glob("*", "com.apple.Music") && glob("*", ""));
        // No `*`: the whole text, any case.
        assert!(glob("COM.APPLE.MUSIC", "com.apple.music"));
        assert!(!glob("com.apple.Music", "com.apple.MusicHelper"));
        // Start and end can't share characters: "a*a" needs two a's.
        assert!(!glob("a*a", "a"));
        assert!(glob("a*a", "aa"));
        // `**` is the same as `*`; an empty pattern matches only nothing.
        assert!(glob("com.**", "com.x"));
        assert!(glob("", "") && !glob("", "x"));
        // Parts in order.
        assert!(glob("com.*.Browser*", "com.brave.Browser.beta"));
        assert!(!glob("com.*.Browser*", "com.Browser"));
    }

    #[test]
    fn menu_bar_items_route_by_any_name() {
        let routes: Vec<serde_json::Value> = serde_json::from_str(
            r#"[
                {"match": ["com.apple.menuextra.wifi"], "icon": "wifi", "card": "wifi"},
                {"match": "com.example.app|status", "card": "off-mod"},
                {"match": ["com.example.*"], "icon": "none"},
                {"match": ["*"], "card": "any"}
            ]"#,
        )
        .unwrap();
        let on = |m: &str| m != "off-mod";
        let wifi = ["com.apple.menuextra.wifi", "com.apple.menuextra.wifi|wifi|0", "com.apple.menuextra.wifi"];
        assert_eq!(pick_item(&routes, &wifi, "icon", on).as_deref(), Some("wifi"));
        assert_eq!(pick_item(&routes, &wifi, "card", on).as_deref(), Some("wifi"));
        // By its key; a switched-off mod falls through to the next route.
        let ex = ["com.example.app|status", "com.example.app|status|0", "com.example.app"];
        assert_eq!(pick_item(&routes, &ex, "card", on).as_deref(), Some("any"));
        assert_eq!(pick_item(&routes, &ex, "card", |_| true).as_deref(), Some("off-mod"));
        // "none" wins over the routes below it.
        assert_eq!(pick_item(&routes, &ex, "icon", on), None);
        assert_eq!(pick_item(&routes, &["org.other"], "icon", on), None);
        assert_eq!(pick_item(&[], &wifi, "icon", on), None);
    }

    #[test]
    fn the_first_route_for_a_place_wins() {
        let routes = parse_routes(r#"[
            {"match": ["com.apple.Music"], "rail": "music", "popover": "music"},
            {"match": ["*Code*"], "rail": "code"},
            {"match": ["com.apple.Safari"], "popover": "none"},
            {"match": ["*"], "popover": "window"}
        ]"#);
        let music = ["com.apple.Music", "Music", "Music.app"];
        assert_eq!(pick(&routes, &music, Place::Rail).as_deref(), Some("music"));
        assert_eq!(pick(&routes, &music, Place::Popover).as_deref(), Some("music"));
        // Code: its own rail mod; the popover falls through to `*`.
        let code = ["com.microsoft.VSCode", "Code", "Visual Studio Code.app"];
        assert_eq!(pick(&routes, &code, Place::Rail).as_deref(), Some("code"));
        assert_eq!(pick(&routes, &code, Place::Popover).as_deref(), Some("window"));
        // Safari: "none" wins over the `*` below it.
        assert_eq!(pick(&routes, &["com.apple.Safari", "Safari"], Place::Popover), None);
        // Anything else: its icon in the rail, the window picture in the popover.
        assert_eq!(pick(&routes, &["com.hnc.Discord", "Discord"], Place::Rail), None);
        assert_eq!(pick(&routes, &["com.hnc.Discord", "Discord"], Place::Popover).as_deref(), Some("window"));
    }
}
