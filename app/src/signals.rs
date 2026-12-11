//! Signals as stored in herdr-core (docs/signal-format.md): read them, follow
//! changes, and write snooze and dismiss state.

use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::Core;

const INDEX: &str = "sidestep.index";

#[derive(Clone, Debug, Deserialize)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    #[allow(dead_code)]
    pub label: Option<String>,
    pub url: Option<String>,
    pub terminal: Option<String>,
    #[serde(default)]
    pub argv: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub snoozed_until: Option<String>,
    #[serde(default)]
    pub dismissed: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Signal {
    #[serde(skip)]
    pub name: String,
    #[allow(dead_code)]
    pub source: String,
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
    #[serde(default = "normal")]
    pub urgency: String,
    pub updated: String,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(skip)]
    pub state: State,
}

fn normal() -> String {
    "normal".into()
}

impl Action {
    pub fn focus_pane(terminal: &str) -> Self {
        Action { kind: "focus-pane".into(), label: Some("Open".into()), terminal: Some(terminal.into()), url: None, argv: Vec::new() }
    }
}

impl Signal {
    pub fn hidden(&self) -> bool {
        self.state.dismissed
            || self.state.snoozed_until.as_deref().and_then(parse_time).is_some_and(|t| t > SystemTime::now())
    }

    pub fn rank(&self) -> u8 {
        match self.urgency.as_str() {
            "high" => 0,
            "low" => 2,
            _ => 1,
        }
    }

    fn state_name(&self) -> String {
        // sig.<source>.<key> and st.<source>.<key> share the tail.
        format!("st{}", &self.name[3..])
    }
}

pub fn parse_time(iso: &str) -> Option<SystemTime> {
    humantime::parse_rfc3339_weak(iso.trim_end_matches('Z')).ok()
}

fn get(core: &Core, name: &str) -> Result<(Value, Value), String> {
    let r = core.call("doc.get", json!({ "name": name })).map_err(|e| e.to_string())?;
    Ok((r["value"].clone(), r["version"].clone()))
}

fn load(core: &Core) -> Result<Vec<Signal>, String> {
    let (index, _) = get(core, INDEX)?;
    let mut out = Vec::new();
    let names = index["signals"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
    for name in names {
        let (value, _) = get(core, &name)?;
        if value.is_null() {
            continue;
        }
        let Ok(mut sig) = serde_json::from_value::<Signal>(value) else { continue };
        sig.name = name;
        let (state, _) = get(core, &sig.state_name())?;
        sig.state = serde_json::from_value(state).unwrap_or_default();
        out.push(sig);
    }
    Ok(out)
}

/// Follows herdr-core on a thread of its own, sending the whole list after
/// every change. Reconnects if core goes away.
pub fn watch() -> async_channel::Receiver<Result<Vec<Signal>, String>> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        loop {
            let (dirty_tx, dirty_rx) = mpsc::channel::<()>();
            let closed = dirty_tx.clone();
            let core = match Core::connect(move |msg| {
                if msg["method"] == "event" || msg["method"] == "missed" {
                    let _ = dirty_tx.send(());
                }
            }) {
                Ok(c) => c,
                Err(e) => {
                    if tx.send_blocking(Err(format!("{e:#}"))).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
            };
            drop(closed);
            // A subscribed connection carries only events from then on, so reads
            // go over a second one.
            let reader = match Core::connect(|_| {}) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send_blocking(Err(format!("{e:#}")));
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
            };
            let subscribed = core.call("events.subscribe", json!({ "docs": ["sig.*", "st.*", INDEX] }));
            if let Err(e) = subscribed {
                let _ = tx.send_blocking(Err(format!("cannot follow herdr-core: {e}")));
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            loop {
                if tx.send_blocking(load(&reader)).is_err() {
                    return; // window gone
                }
                // Wait for a change, then let a burst of writes settle.
                if dirty_rx.recv().is_err() {
                    break; // connection closed
                }
                std::thread::sleep(Duration::from_millis(100));
                while dirty_rx.try_recv().is_ok() {}
            }
            let _ = tx.send_blocking(Err("lost herdr-core; reconnecting".into()));
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    rx
}

/// Read-modify-write a signal's state document, retrying on conflicts.
fn change_state(sig: &Signal, change: impl Fn(&mut Value) + Send + 'static) {
    let name = sig.state_name();
    std::thread::spawn(move || {
        let Ok(core) = Core::connect(|_| {}) else { return };
        for _ in 0..8 {
            let Ok((value, version)) = get(&core, &name) else { return };
            let mut next = if value.is_object() { value } else { json!({ "v": 1, "snoozedUntil": null, "dismissed": false }) };
            change(&mut next);
            match core.call("doc.set", json!({ "name": name, "value": next, "version": version })) {
                Ok(_) => return,
                Err(e) if e.kind.as_deref() == Some("conflict") => continue,
                Err(e) => {
                    eprintln!("sidestep: cannot write {name}: {e}");
                    return;
                }
            }
        }
    });
}

pub fn snooze(sig: &Signal, for_: Duration) {
    let until = humantime::format_rfc3339_millis(SystemTime::now() + for_).to_string();
    change_state(sig, move |s| s["snoozedUntil"] = json!(until));
}

pub fn dismiss(sig: &Signal) {
    change_state(sig, |s| s["dismissed"] = json!(true));
}
