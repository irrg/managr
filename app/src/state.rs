//! Small things Managr remembers between launches, in
//! `~/.config/managr/state.json`: the order of unpinned apps, the Dock's
//! saved settings while the rail hides it, migrations done. Keys an older
//! Managr wrote (`managed`, `last_space`, `menubar_saved`) are read past
//! and kept.

use serde_json::{Map, Value};

fn path() -> std::path::PathBuf {
    // A test's own, beside its scratch settings.json.
    #[cfg(test)]
    if let Some(dir) = crate::settings::scratch_dir() {
        return dir.join("state.json");
    }
    crate::paths::config().join("state.json")
}

fn read() -> Map<String, Value> {
    read_at(&path())
}

/// For reading: the file, else its last good copy, else empty.
fn read_at(path: &std::path::Path) -> Map<String, Value> {
    parse_at(path).or_else(|_| parse_at(&backup(path))).unwrap_or_default()
}

/// The file as it is: empty if missing, an error if it doesn't parse.
fn parse_at(path: &std::path::Path) -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(e.to_string()),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err("not an object".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn backup(path: &std::path::Path) -> std::path::PathBuf {
    path.with_extension("json.bak")
}

/// Runs `f` holding the state lock: a mutex for this process, and flock
/// on a lock file for other processes (a second Managr, a helper).
fn locked<T>(path: &std::path::Path, f: impl FnOnce() -> T) -> T {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    unsafe extern "C" {
        fn flock(fd: i32, op: i32) -> i32;
    }
    const EXCLUSIVE: i32 = 2;
    use std::os::fd::AsRawFd;
    let lock = path.with_extension("json.lock");
    if let Some(dir) = lock.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock);
    if let Ok(file) = &file {
        unsafe { flock(file.as_raw_fd(), EXCLUSIVE) };
    }
    // Released when `file` closes.
    f()
}

/// The keys saved, in no order: none before Managr has saved anything.
pub fn keys() -> Vec<String> {
    read().keys().cloned().collect()
}

pub fn get(key: &str) -> Option<Value> {
    read().get(key).cloned()
}

pub fn set(key: &str, value: Value) {
    let _ = set_at(&path(), key, value);
}

/// `set`, saying whether it landed.
pub fn try_set(key: &str, value: Value) -> Result<(), String> {
    set_at(&path(), key, value)
}

pub fn get_strings(key: &str) -> Vec<String> {
    read().get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect()
}

pub fn set_strings(key: &str, list: &[String]) {
    let _ = set_at(&path(), key, list.to_vec());
}

fn set_at(path: &std::path::Path, key: &str, value: impl Into<Value>) -> Result<(), String> {
    let value = value.into();
    locked(path, || {
        // A file that doesn't parse isn't written over: it may hold saves
        // (the Dock's) that a fresh file would lose.
        let mut state = match parse_at(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("managr: state.json can't be read ({e}), so {key} isn't saved; fix or remove it");
                return Err(e);
            }
        };
        if !state.is_empty() {
            let _ = crate::settings::write_atomic(&backup(path), &Value::Object(state.clone()).to_string());
        }
        state.insert(key.into(), value);
        crate::settings::write_atomic(path, &Value::Object(state).to_string()).inspect_err(|e| eprintln!("managr: cannot save {key} in state.json: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_keeps_other_keys() {
        let path = std::env::temp_dir().join(format!("managr-state-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(read_at(&path).is_empty());
        let _ = set_at(&path, "managed", true);
        let _ = set_at(&path, "pinned", false);
        let m = read_at(&path);
        assert_eq!(m.get("managed"), Some(&Value::Bool(true)));
        assert_eq!(m.get("pinned"), Some(&Value::Bool(false)));
        std::fs::write(&path, "garbage").unwrap();
        assert!(parse_at(&path).is_err());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(backup(&path));
    }

    #[test]
    fn keys_nothing_reads_any_more_still_load_and_stay() {
        // An older Managr's saves (the menu bar's originals, say): read
        // past, and kept when another key is saved.
        let path = std::env::temp_dir().join(format!("managr-state-old-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"menubar_saved":{"x":1},"managed":true}"#).unwrap();
        assert_eq!(read_at(&path).get("managed"), Some(&Value::Bool(true)));
        let _ = set_at(&path, "pinned", false);
        assert!(parse_at(&path).unwrap().contains_key("menubar_saved"));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(backup(&path));
    }

    #[test]
    fn a_broken_file_is_never_written_over() {
        let path = std::env::temp_dir().join(format!("managr-state-broken-{}.json", std::process::id()));
        let _ = std::fs::remove_file(backup(&path));
        let _ = set_at(&path, "a", 1);
        let _ = set_at(&path, "b", 2);
        std::fs::write(&path, "{broken").unwrap();
        assert!(set_at(&path, "c", 3).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{broken");
        // Reads fall back to the last good copy.
        assert_eq!(read_at(&path).get("a"), Some(&Value::from(1)));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(backup(&path));
    }

    #[test]
    fn writes_from_many_threads_all_land() {
        let path = std::env::temp_dir().join(format!("managr-state-threads-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let threads: Vec<_> = (0..16)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || set_at(&path, &format!("k{i}"), i))
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap().unwrap());
        assert_eq!(parse_at(&path).unwrap().len(), 16);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(backup(&path));
    }
}
