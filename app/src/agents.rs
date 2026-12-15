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
    /// False for a plain terminal (a shell, a server): listed, but with no
    /// status of its own.
    pub is_agent: bool,
    /// Where herdr shows it ("gogeekout / 1"), from its `where` label.
    pub place: Option<String>,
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
    let name = display_name(name);
    let msg = status.and_then(|s| s.get("msg")).and_then(Value::as_str).filter(|m| !m.is_empty());
    let cwd = t["foreground"]["cwd"].as_str().or(t["cwd"].as_str());
    Some(Agent {
        terminal: t["address"].as_str()?.to_string(),
        name,
        detail: msg.unwrap_or(rest).to_string(),
        folder: cwd.and_then(|c| c.rsplit('/').next()).filter(|f| !f.is_empty()).map(String::from),
        activity,
        is_agent: true,
        place: place(t),
    })
}

fn place(t: &Value) -> Option<String> {
    t["labels"]["where"].as_str().filter(|w| !w.is_empty()).map(String::from)
}

/// A live terminal that isn't an agent: named for what runs in it (or its
/// title), placed by its folder.
fn shell(t: &Value) -> Option<Agent> {
    if t["state"] != "live" {
        return None;
    }
    let program = t["foreground"]["name"].as_str().unwrap_or_default();
    let title = t["title"].as_str().unwrap_or_default().trim();
    let name = if !title.is_empty() { title } else if !program.is_empty() { program } else { "Terminal" };
    let cwd = t["foreground"]["cwd"].as_str().or(t["cwd"].as_str());
    Some(Agent {
        terminal: t["address"].as_str()?.to_string(),
        name: name.to_string(),
        detail: String::new(),
        folder: cwd.and_then(|c| c.rsplit('/').next()).filter(|f| !f.is_empty()).map(String::from),
        activity: Activity::Idle,
        is_agent: false,
        place: place(t),
    })
}

/// Every live terminal: agents first, most urgent first, then the others by
/// where they are.
fn list(terminals: &BTreeMap<String, Value>) -> Vec<Agent> {
    let mut out: Vec<Agent> = terminals.values().filter_map(|t| agent(t).or_else(|| shell(t))).collect();
    out.sort_by(|a, b| {
        (!a.is_agent, a.activity, &a.place, &a.name).cmp(&(!b.is_agent, b.activity, &b.place, &b.name))
    });
    out
}

/// How an agent is called: known ones by their product name, others
/// capitalized ("claude-code" → "Claude Code", "my-bot" → "My-bot").
fn display_name(name: &str) -> String {
    match name {
        "claude" | "claude-code" => "Claude Code".into(),
        "codex" => "Codex".into(),
        "gemini" => "Gemini CLI".into(),
        "cursor-agent" => "Cursor Agent".into(),
        "" => "Agent".into(),
        _ => {
            let mut chars = name.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
        }
    }
}

/// Applies one herdr-core event to a terminal record, as herdr-core's
/// schema says (`schema/README.md`, "Events").
fn apply(t: &mut Value, kind: &str, data: &Value) {
    let Some(t) = t.as_object_mut() else { return };
    match kind {
        // The data is the foreground process itself (or null), not a patch.
        "foreground" => {
            t.insert("foreground".into(), data.clone());
        }
        // `state` here is the word the turn ended on ("done"), not the
        // terminal's state: only the counter applies.
        "turn" => {
            t.insert("turn".into(), data["turn"].clone());
        }
        // Newly matching terminals come with their whole record.
        "labels" if data.get("record").is_some_and(Value::is_object) => {
            *t = data["record"].as_object().cloned().unwrap_or_default();
        }
        _ => {
            for (k, v) in data.as_object().into_iter().flatten() {
                t.insert(k.clone(), v.clone());
            }
            if matches!(kind, "finished" | "lost") {
                t.remove("foreground");
            }
            if kind == "finished" {
                t.insert("state".into(), json!("finished"));
            }
        }
    }
}

/// The agent list as last read, for mods (`agents()`).
static LATEST: Mutex<Vec<Agent>> = Mutex::new(Vec::new());

/// The agents and terminals as last read. The first call starts following
/// herdr-core, so a list is kept whoever else is watching.
pub fn latest() -> Vec<Agent> {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let rx = watch();
        std::thread::spawn(move || while rx.recv_blocking().is_ok() {});
    });
    LATEST.lock().unwrap().clone()
}

impl Agent {
    /// As mods see it (`agents()`).
    pub fn to_json(&self) -> Value {
        let activity = match self.activity {
            Activity::Blocked => "blocked",
            Activity::Error => "error",
            Activity::Working => "working",
            Activity::Done => "done",
            Activity::Idle => "idle",
        };
        json!({
            "terminal": self.terminal, "name": self.name, "detail": self.detail, "folder": self.folder,
            "activity": activity, "is_agent": self.is_agent, "place": self.place,
        })
    }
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
                                apply(t, kind.unwrap_or_default(), &p["data"]);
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
                *LATEST.lock().unwrap() = agents.clone();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn term(v: Value) -> Value {
        let mut base = json!({"address": "t1", "state": "live", "foreground": {"name": "zsh", "cwd": "/Users/x/src/managr"}});
        for (k, val) in v.as_object().unwrap() {
            base[k] = val.clone();
        }
        base
    }

    #[test]
    fn plain_shells_are_not_agents() {
        assert!(agent(&term(json!({}))).is_none());
    }

    #[test]
    fn dead_terminals_are_not_agents() {
        assert!(agent(&term(json!({"state": "exited", "foreground": {"name": "claude"}}))).is_none());
    }

    #[test]
    fn known_programs_are_agents() {
        let a = agent(&term(json!({"foreground": {"name": "codex", "cwd": "/a/b/proj"}, "title": "fixing"}))).unwrap();
        assert_eq!(a.name, "Codex");
        assert_eq!(a.folder.as_deref(), Some("proj"));
        assert_eq!(a.detail, "fixing");
        assert!(a.activity == Activity::Idle);
    }

    #[test]
    fn claude_title_marks() {
        let idle = agent(&term(json!({"foreground": {"name": "claude"}, "title": "✳ Refactor tabs"}))).unwrap();
        assert!(idle.activity == Activity::Idle);
        assert_eq!(idle.detail, "Refactor tabs");
        let busy = agent(&term(json!({"foreground": {"name": "claude"}, "title": "⠂ Refactor tabs"}))).unwrap();
        assert!(busy.activity == Activity::Working);
        // A path title is not a mark.
        let path = agent(&term(json!({"foreground": {"name": "claude"}, "title": "~/src"}))).unwrap();
        assert_eq!(path.detail, "~/src");
    }

    #[test]
    fn status_wins_over_title() {
        let a = agent(&term(json!({
            "title": "⠂ busy",
            "status": {"state": "blocked", "app": "claude", "msg": "Allow edit?"}
        })))
        .unwrap();
        assert!(a.activity == Activity::Blocked);
        assert_eq!(a.name, "Claude Code");
        assert_eq!(a.detail, "Allow edit?");
    }

    #[test]
    fn terminal_name_wins() {
        let a = agent(&term(json!({"name": "reviewer", "foreground": {"name": "claude"}}))).unwrap();
        assert_eq!(a.name, "Reviewer");
    }

    #[test]
    fn events_apply_as_herdr_core_documents() {
        let mut t = json!({"address": "t5", "state": "live", "foreground": {"name": "zsh", "cwd": "/x"}});
        apply(&mut t, "foreground", &json!({"pid": 9, "name": "claude", "argv": ["claude"], "cwd": "/Users/x/src/managr"}));
        assert_eq!(t["foreground"]["name"], "claude");
        assert!(t.get("name").is_none(), "foreground fields stay inside foreground");
        apply(&mut t, "status", &json!({"status": {"app": "claude-code", "state": "working"}, "reported": true}));
        assert_eq!(agent(&t).unwrap().folder.as_deref(), Some("managr"));
        // A finished turn leaves the terminal live.
        apply(&mut t, "turn", &json!({"turn": 3, "state": "done"}));
        assert_eq!(t["state"], "live");
        assert_eq!(t["turn"], 3);
        assert!(agent(&t).is_some());
        apply(&mut t, "finished", &json!({"reason": "exited", "exit_code": 0}));
        assert!(agent(&t).is_none());
        assert!(t.get("foreground").is_none());
    }

    #[test]
    fn plain_terminals_follow_agents() {
        let mut m = BTreeMap::new();
        m.insert("t3".into(), json!({"address": "t3", "state": "live", "title": "", "foreground": {"name": "zsh", "cwd": "/Users/x/src/gogeekout"}, "labels": {"where": "gogeekout / 1"}}));
        m.insert("t5".into(), json!({"address": "t5", "state": "live", "title": "Fix", "foreground": {"name": "claude", "cwd": "/Users/x/src/managr"}, "status": {"app": "claude-code", "state": "working"}}));
        m.insert("t9".into(), json!({"address": "t9", "state": "finished", "foreground": null}));
        let all = list(&m);
        assert_eq!(all.iter().map(|a| (a.terminal.as_str(), a.is_agent)).collect::<Vec<_>>(), [("t5", true), ("t3", false)]);
        assert_eq!(all[1].name, "zsh");
        assert_eq!(all[1].place.as_deref(), Some("gogeekout / 1"));
    }

    #[test]
    fn list_puts_urgent_first() {
        let mut m = BTreeMap::new();
        m.insert("a".into(), term(json!({"address": "a", "name": "zed", "status": {"state": "done"}})));
        m.insert("b".into(), term(json!({"address": "b", "name": "amy", "status": {"state": "working"}})));
        m.insert("c".into(), term(json!({"address": "c", "name": "bob", "status": {"state": "blocked"}})));
        m.insert("d".into(), term(json!({"address": "d"})));
        let names: Vec<String> = list(&m).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Bob", "Amy", "Zed", "zsh"], "the plain terminal comes last");
    }
}
