//! Agents running in herdr terminals, followed live from herdr-core's event
//! stream (the same one the herdr-agents adapter reads).
//!
//! A terminal counts as an agent when it reports an OSC 7501 status, or when
//! its foreground program is a known coding agent.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::core::Core;

const KNOWN: &[&str] = &["claude", "codex", "gemini", "aider", "opencode", "amp", "cursor-agent", "goose"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Activity {
    Blocked,
    Error,
    Working,
    Done,
    Idle,
}

#[derive(Clone)]
pub struct Agent {
    pub terminal: String,
    pub name: String,
    pub detail: String,
    pub folder: Option<String>,
    pub activity: Activity,
}

fn agent(t: &Value) -> Option<Agent> {
    if t["state"] != "live" {
        return None;
    }
    let status = t["status"].as_object();
    let program = t["foreground"]["name"].as_str().unwrap_or_default();
    if status.is_none() && !KNOWN.contains(&program) {
        return None;
    }
    let title = t["title"].as_str().unwrap_or_default();
    // Claude Code puts ✳ before its title when idle and a spinner while working.
    let (mark, rest) = match title.chars().next() {
        Some(c) if !c.is_alphanumeric() && c != '/' && c != '~' => (Some(c), title[c.len_utf8()..].trim()),
        _ => (None, title.trim()),
    };
    let activity = match status.and_then(|s| s.get("state")).and_then(Value::as_str) {
        Some("blocked") => Activity::Blocked,
        Some("error") => Activity::Error,
        Some("done") => Activity::Done,
        Some("working") => Activity::Working,
        Some(_) => Activity::Idle,
        None => match mark {
            Some('✳') | None => Activity::Idle,
            Some(_) => Activity::Working,
        },
    };
    let name = t["name"]
        .as_str()
        .or_else(|| status.and_then(|s| s.get("app")).and_then(Value::as_str))
        .unwrap_or(program);
    let mut chars = name.chars();
    let name = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_else(|| "Agent".into());
    let msg = status.and_then(|s| s.get("msg")).and_then(Value::as_str).filter(|m| !m.is_empty());
    let cwd = t["foreground"]["cwd"].as_str().or(t["cwd"].as_str());
    Some(Agent {
        terminal: t["address"].as_str()?.to_string(),
        name,
        detail: msg.unwrap_or(rest).to_string(),
        folder: cwd.and_then(|c| c.rsplit('/').next()).filter(|f| !f.is_empty()).map(String::from),
        activity,
    })
}

fn list(terminals: &BTreeMap<String, Value>) -> Vec<Agent> {
    let mut out: Vec<Agent> = terminals.values().filter_map(agent).collect();
    out.sort_by(|a, b| a.activity.cmp(&b.activity).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Follows herdr-core on a thread, sending the agent list after every change.
pub fn watch() -> async_channel::Receiver<Vec<Agent>> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        loop {
            let terminals: Arc<Mutex<BTreeMap<String, Value>>> = Default::default();
            let (dirty_tx, dirty_rx) = std::sync::mpsc::channel::<()>();
            let seq = Arc::new(Mutex::new(-1i64));
            let (t2, s2) = (terminals.clone(), seq.clone());
            let core = Core::connect(move |msg| {
                let p = &msg["params"];
                let mut map = t2.lock().unwrap();
                match msg["method"].as_str() {
                    Some("event") => {
                        let n = p["seq"].as_i64().unwrap_or(0);
                        let mut last = s2.lock().unwrap();
                        if n <= *last {
                            return;
                        }
                        *last = n;
                        let Some(address) = p["terminal"].as_str() else { return };
                        match p["type"].as_str() {
                            Some("removed") => {
                                map.remove(address);
                            }
                            Some("created" | "restarted") => {
                                map.insert(address.into(), p["data"].clone());
                            }
                            kind => {
                                let Some(t) = map.get_mut(address) else { return };
                                if let (Some(t), Some(d)) = (t.as_object_mut(), p["data"].as_object()) {
                                    for (k, v) in d {
                                        t.insert(k.clone(), v.clone());
                                    }
                                    if kind == Some("finished") {
                                        t.insert("state".into(), json!("finished"));
                                    }
                                }
                            }
                        }
                    }
                    Some("missed") => {
                        *s2.lock().unwrap() = p["seq"].as_i64().unwrap_or(-1);
                        map.clear();
                        for t in p["terminals"].as_array().into_iter().flatten() {
                            if let Some(a) = t["address"].as_str() {
                                map.insert(a.into(), t.clone());
                            }
                        }
                    }
                    _ => return,
                }
                let _ = dirty_tx.send(());
            });
            let Ok(core) = core else {
                std::thread::sleep(Duration::from_secs(5));
                continue;
            };
            let Ok(snap) = core.call("events.subscribe", json!({})) else {
                std::thread::sleep(Duration::from_secs(5));
                continue;
            };
            {
                let mut map = terminals.lock().unwrap();
                *seq.lock().unwrap() = snap["seq"].as_i64().unwrap_or(-1);
                for t in snap["terminals"].as_array().into_iter().flatten() {
                    if let Some(a) = t["address"].as_str() {
                        map.insert(a.into(), t.clone());
                    }
                }
            }
            loop {
                let agents = list(&terminals.lock().unwrap());
                if tx.send_blocking(agents).is_err() {
                    return;
                }
                if dirty_rx.recv().is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
                while dirty_rx.try_recv().is_ok() {}
            }
            let _ = tx.send_blocking(Vec::new());
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    rx
}
