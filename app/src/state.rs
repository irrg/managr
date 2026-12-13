//! Small things Sidestep remembers between launches, in
//! `~/.config/sidestep/state.json`: whether ⌥Z was on, whether the rail is
//! pinned, the order of unpinned apps.

use serde_json::{Map, Value};

fn path() -> std::path::PathBuf {
    // A test's own, beside its scratch settings.json.
    #[cfg(test)]
    if let Some(dir) = crate::settings::scratch_dir() {
        return dir.join("state.json");
    }
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/state.json")
}

fn read() -> Map<String, Value> {
    read_at(&path())
}

fn read_at(path: &std::path::Path) -> Map<String, Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn get_bool(key: &str) -> Option<bool> {
    read().get(key).and_then(Value::as_bool)
}

pub fn set_bool(key: &str, value: bool) {
    set_at(&path(), key, value);
}

pub fn get(key: &str) -> Option<Value> {
    read().get(key).cloned()
}

pub fn set(key: &str, value: Value) {
    set_at(&path(), key, value);
}

pub fn get_strings(key: &str) -> Vec<String> {
    read().get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect()
}

pub fn set_strings(key: &str, list: &[String]) {
    set_at(&path(), key, list.to_vec());
}

fn set_at(path: &std::path::Path, key: &str, value: impl Into<Value>) {
    let mut state = read_at(path);
    state.insert(key.into(), value.into());
    let _ = std::fs::write(path, Value::Object(state).to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_keeps_other_keys() {
        let path = std::env::temp_dir().join(format!("sidestep-state-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(read_at(&path).is_empty());
        set_at(&path, "managed", true);
        set_at(&path, "pinned", false);
        let m = read_at(&path);
        assert_eq!(m.get("managed"), Some(&Value::Bool(true)));
        assert_eq!(m.get("pinned"), Some(&Value::Bool(false)));
        std::fs::write(&path, "garbage").unwrap();
        assert!(read_at(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
