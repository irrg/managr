//! Small things marmot remembers between launches, in
//! `~/.config/marmot/state.json`: whether ⌥Z was on, whether the rail is pinned.

use serde_json::{Map, Value};

fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/marmot/state.json")
}

fn read() -> Map<String, Value> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn get_bool(key: &str) -> Option<bool> {
    read().get(key).and_then(Value::as_bool)
}

pub fn set_bool(key: &str, value: bool) {
    let mut state = read();
    state.insert(key.into(), Value::Bool(value));
    let _ = std::fs::write(path(), Value::Object(state).to_string());
}
