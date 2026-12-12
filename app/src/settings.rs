//! Your settings, in `~/.config/sidestep/settings.json`: one block per mod,
//! holding only what you changed from its defaults. Each mod declares its
//! settings, with defaults, under `"settings"` in its `mod.json` (mod spec
//! 0.2); the rail's own settings are the `rail` mod's.
//!
//! ```json
//! { "rail": { "side": "right", "margin": 5 }, "calendar": { "refresh": 60 } }
//! ```
//!
//! What Sidestep only tracks for itself (app order, the last space) stays in
//! state.json.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::SystemTime;

use serde_json::{Map, Value};

pub fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/settings.json")
}

thread_local! {
    /// The file as last read, and its modification time then.
    static CACHE: RefCell<Option<(Option<SystemTime>, Map<String, Value>)>> = const { RefCell::new(None) };
}

fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

/// The whole file, read again only when it changed on disk.
fn all() -> Map<String, Value> {
    let stamp = modified();
    CACHE.with_borrow_mut(|cache| {
        if let Some((at, map)) = cache.as_ref()
            && *at == stamp
        {
            return map.clone();
        }
        let map = parse(&std::fs::read_to_string(path()).unwrap_or_default()).unwrap_or_default();
        *cache = Some((stamp, map.clone()));
        map
    })
}

/// The file's text, as an object; an error in words when it isn't one.
pub fn parse(text: &str) -> Result<Map<String, Value>, String> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("Settings must be one object: { \"mod\": { … } }".into()),
        Err(e) => Err(format!("Line {}, column {}: {}", e.line(), e.column(), plain(&e))),
    }
}

fn plain(e: &serde_json::Error) -> String {
    let s = e.to_string();
    // serde's message ends with its own "at line … column …".
    s.split(" at line ").next().unwrap_or(&s).to_string()
}

/// A setting you've set for a mod, if any.
pub fn get(name: &str, key: &str) -> Option<Value> {
    all().get(name)?.get(key).cloned().filter(|v| !v.is_null())
}

/// Sets (or, with null, clears) one of a mod's settings and saves the file.
pub fn set(name: &str, key: &str, value: Value) {
    let mut map = all();
    let block = map.entry(name.to_string()).or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(block) = block {
        if value.is_null() {
            block.remove(key);
        } else {
            block.insert(key.to_string(), value);
        }
    }
    write(&map);
}

fn write(map: &Map<String, Value>) {
    let text = serde_json::to_string_pretty(&Value::Object(map.clone())).unwrap_or_else(|_| "{}".into()) + "\n";
    if let Some(dir) = path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path(), text);
}

/// The file's text for editing (an empty object when there's none yet).
pub fn text() -> String {
    std::fs::read_to_string(path()).ok().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "{\n}\n".into())
}

/// Saves edited text, if it's valid; the error in words if not.
pub fn save_text(text: &str) -> Result<(), String> {
    parse(text)?;
    if let Some(dir) = path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(path(), if text.ends_with('\n') { text.to_string() } else { format!("{text}\n") }).map_err(|e| e.to_string())
}

/// A mod's settings with its defaults filled in: its `mod.json` schema's
/// defaults, then what you set.
pub fn values(name: &str, schema: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(fields) = schema.as_object() {
        for (key, field) in fields {
            if let Some(default) = field.get("default") {
                out.insert(key.clone(), default.clone());
            }
        }
    }
    if let Some(Value::Object(mine)) = all().get(name) {
        for (k, v) in mine {
            if !v.is_null() {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

thread_local! {
    static SEEN: RefCell<Option<Option<SystemTime>>> = const { RefCell::new(None) };
}

/// Whether the file changed since this was last asked (false the first time).
pub fn changed() -> bool {
    let now = modified();
    SEEN.with_borrow_mut(|seen| {
        let was = seen.replace(now);
        matches!(was, Some(w) if w != now)
    })
}

/// The rail's settings lived in state.json before 0.2: moved here once.
pub fn migrate() {
    if all().contains_key("rail") {
        return;
    }
    let mut rail = Map::new();
    let moves = [
        ("rail_side", "side"),
        ("rail_anchor", "anchor"),
        ("rail_length", "length"),
        ("rail_margin", "margin"),
        ("rail_hidden", "hidden"),
        ("pinned", "wide"),
        ("pinned_size", "pinned_size"),
        ("spaces_size", "spaces_size"),
    ];
    for (old, new) in moves {
        if let Some(v) = crate::state::get(old).filter(|v| !v.is_null()) {
            rail.insert(new.into(), v);
        }
    }
    let mut map = all();
    map.insert("rail".into(), Value::Object(rail));
    write(&map);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_objects_and_explains_errors() {
        assert!(parse("").unwrap().is_empty());
        assert_eq!(parse(r#"{"rail":{"margin":5}}"#).unwrap()["rail"]["margin"], 5);
        assert!(parse("[1]").unwrap_err().contains("one object"));
        let e = parse("{\n  \"rail\": {,}\n}").unwrap_err();
        assert!(e.starts_with("Line 2"), "{e}");
    }
}
