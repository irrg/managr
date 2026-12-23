//! A stand-in for herdr-app's `herdr` module, so a herdr mod (the Asks panel)
//! can run inside Managr unchanged.
//!
//! herdr-app owns the real thing; this rebuilds what a mod reads from outside
//! it: spaces, tabs and agents from `herdr-app ls`, terminals from `hc ls`,
//! shared values from herdr-app's `shared.json`. Commands go to herdr-app
//! through `herdr-app do`. Only what mods in use need is here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use herdr_shell::{HostError, HostModule, HostObject, HostValue};
use serde_json::{Value, json};

/// herdr-app's home (where its mods, icons and shared.json are).
pub fn home() -> PathBuf {
    std::env::var_os("HERDR_APP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app"))
}

/// A herdr mod's folder, if it's installed.
pub fn mod_dir(name: &str) -> Option<PathBuf> {
    let dir = home().join("mods").join(name);
    dir.join("main.js").is_file().then_some(dir)
}

/// Whether herdr's Asks panel has a card waiting for you (in any space):
/// read from the shared state it keeps, `asks.state`.
pub fn asks_waiting() -> bool {
    let shared = shared_file();
    shared.reload();
    has_waiting_ask(&shared.get("asks.state"))
}

/// A card is waiting until it's answered, dismissed or settled: pending,
/// being sent, or failed to send.
fn has_waiting_ask(state: &Value) -> bool {
    state
        .get("asks")
        .and_then(Value::as_array)
        .is_some_and(|asks| asks.iter().any(|a| matches!(a.get("state").and_then(Value::as_str), Some("pending" | "sending" | "failed"))))
}

/// What herdr-app and herdr-core last said, refreshed by [`poll`].
#[derive(Default)]
struct Snapshot {
    /// `herdr-app ls`: { spaces: [...] }.
    layout: Value,
    /// `hc ls --json`: terminal records by address.
    terminals: Vec<Value>,
}

fn snapshot() -> &'static Mutex<Snapshot> {
    static S: OnceLock<Mutex<Snapshot>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn run_json(program: &str, args: &[&str]) -> Option<Value> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| serde_json::from_slice(&out.stdout).ok()).flatten()
}

/// Reads herdr-app and herdr-core once. True when anything changed (mods
/// should redraw).
pub fn poll() -> bool {
    let hc = crate::core::hc_path();
    let app = herdr_app_path();
    let layout = run_json(&app, &["ls"]).unwrap_or(Value::Null);
    let mut terminals = run_json(&hc, &["ls", "--json"])
        .and_then(|v| v["terminals"].as_array().cloned())
        .unwrap_or_default();
    // `hc ls` gives a status as one word and leaves out what a blocked agent
    // asks; Asks compares that message to know a dialog is still the same
    // one. So a blocked terminal's whole report comes from `hc get`.
    for t in terminals.iter_mut() {
        if t["status"].as_str() == Some("blocked")
            && let Some(address) = t["address"].as_str().map(str::to_owned)
            && let Some(full) = run_json(&hc, &["get", &address, "--json"])
            && full["status"].is_object()
        {
            t["status"] = full["status"].clone();
        }
    }
    let shared_changed = shared_file().reload();
    let mut s = snapshot().lock().unwrap();
    let changed = s.layout != layout || s.terminals != terminals;
    s.layout = layout;
    s.terminals = terminals;
    changed || shared_changed
}

/// Focuses a herdr terminal's pane, as a signal's `focus-pane` action asks.
pub fn focus_pane(terminal: &str) {
    let args = json!({ "terminal": terminal }).to_string();
    if let Err(e) = Command::new(herdr_app_path()).args(["do", "pane.focus", &args]).spawn() {
        eprintln!("managr: cannot focus the pane: {e}");
    }
}

fn herdr_app_path() -> String {
    std::env::var("MANAGR_HERDR_APP").unwrap_or_else(|_| {
        let local = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/herdr-app");
        if local.is_file() { local.to_string_lossy().into_owned() } else { "herdr-app".into() }
    })
}

/// herdr-app's shared.json, with Managr's own writes laid over it until
/// herdr-app writes the file again (its version is the truth then).
#[derive(Default)]
struct Shared {
    file: serde_json::Map<String, Value>,
    modified: Option<SystemTime>,
    mine: HashMap<String, (Value, SystemTime)>,
}

fn shared_file() -> &'static SharedCell {
    static S: OnceLock<SharedCell> = OnceLock::new();
    S.get_or_init(|| SharedCell(Mutex::new(Shared::default())))
}

struct SharedCell(Mutex<Shared>);

impl SharedCell {
    /// Rereads shared.json if it changed. True when it did.
    fn reload(&self) -> bool {
        let path = home().join("shared.json");
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut s = self.0.lock().unwrap();
        if modified == s.modified {
            return false;
        }
        s.modified = modified;
        s.file = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        // herdr-app has written since: its values win.
        if let Some(m) = modified {
            s.mine.retain(|_, (_, at)| *at > m);
        }
        true
    }

    fn get(&self, key: &str) -> Value {
        let s = self.0.lock().unwrap();
        s.mine.get(key).map(|(v, _)| v.clone()).or_else(|| s.file.get(key).cloned()).unwrap_or(Value::Null)
    }

    fn set(&self, key: &str, value: Value) {
        self.0.lock().unwrap().mine.insert(key.to_string(), (value, SystemTime::now()));
    }
}

/// herdr's `spaces()`: each space with its tabs, the shown one `active`.
fn spaces(layout: &Value) -> Value {
    let list = layout["spaces"].as_array().cloned().unwrap_or_default();
    Value::Array(
        list.into_iter()
            .map(|s| {
                json!({
                    "id": s["id"], "name": s["name"], "named": true, "folder": s["folder"],
                    "machine": s["machine"], "branch": null, "active": s["active"],
                    "status": null, "tabs": s["tabs"],
                })
            })
            .collect(),
    )
}

/// herdr's `agents()`: terminals that report a status, with where they are.
fn agents(layout: &Value, terminals: &[Value]) -> Value {
    let mut out = Vec::new();
    for space in layout["spaces"].as_array().into_iter().flatten() {
        for (tab_index, tab) in space["tabs"].as_array().into_iter().flatten().enumerate() {
            for t in tab["terminals"].as_array().into_iter().flatten() {
                if t["status"].is_null() && t["app"].is_null() {
                    continue;
                }
                let address = t["terminal"].as_str().unwrap_or_default();
                let record = terminals.iter().find(|r| r["address"] == address);
                out.push(json!({
                    "address": address, "pane": t["pane"], "space": space["id"], "space_name": space["name"],
                    "tab": tab["id"], "tab_index": tab_index, "tab_name": tab["name"],
                    "status": t["status"].as_str().unwrap_or("idle"), "since": null, "app": t["app"],
                    "program": program(t["app"].as_str()), "title": record.map(|r| r["title"].clone()).unwrap_or(json!("")),
                    "pane_name": t["name"], "seq": 0, "pinned": false, "focused": false,
                }));
            }
        }
    }
    Value::Array(out)
}

/// herdr's Program for a reported app: enough for a name and an icon.
fn program(app: Option<&str>) -> Value {
    match app {
        Some("claude-code") | Some("claude") => json!({"key": "claude", "name": "Claude Code", "icon": "icons/claude.svg", "tint": false, "tile": null, "color": null, "shell": false, "agent": true}),
        Some(other) => json!({"key": other, "name": other, "icon": null, "tint": false, "tile": null, "color": null, "shell": false, "agent": true}),
        None => json!({"key": "shell", "name": "Terminal", "icon": null, "tint": false, "tile": null, "color": null, "shell": true, "agent": false}),
    }
}

/// herdr's `terminals()`: core records with `status` as a word.
fn terminals(list: &[Value]) -> Value {
    Value::Array(
        list.iter()
            .map(|t| {
                let mut t = t.clone();
                // A report (`hc get`: {state, msg, …}) or just its word (`hc ls`).
                let word = t["status"].as_str().or_else(|| t["status"]["state"].as_str()).map(String::from);
                if let Some(o) = t.as_object_mut() {
                    let report = match o.remove("status") {
                        Some(Value::String(w)) => json!({ "state": w }),
                        Some(report) => report,
                        None => Value::Null,
                    };
                    o.insert("report".into(), report);
                    o.insert("status".into(), word.map(Value::String).unwrap_or(Value::Null));
                    o.insert("selection".into(), Value::Null);
                }
                t
            })
            .collect(),
    )
}

/// herdr's `focused()`: the shown space and tab (Managr can't know the pane).
fn focused(layout: &Value) -> Value {
    let Some(space) = layout["spaces"].as_array().into_iter().flatten().find(|s| s["active"] == true) else {
        return Value::Null;
    };
    let tab = space["tabs"].as_array().into_iter().flatten().find(|t| t["active"] == true);
    json!({
        "space": space["id"], "tab": tab.map(|t| t["id"].clone()).unwrap_or(Value::Null),
        "pane": null, "terminal": null, "shown": null, "agent": null, "cwd": null, "selection": null,
    })
}

/// herdr's theme names, in Managr's colors: the theme's roles where herdr
/// has one of the same meaning. herdr's hover and selected stay its own
/// washes, a step apart from Managr's (a line's colour, the current tile).
fn theme() -> Value {
    let p = crate::palette::p();
    let (hex, css) = (crate::mods::hex, crate::theme::css);
    json!({
        "background": hex(p.column), "surface": hex(p.surface), "canvas": hex(p.rail), "chrome": hex(p.rail),
        "popover": hex(p.column), "raised": hex(p.raised), "hover": hex(p.wash(0.1)), "selected": hex(p.wash(0.16)),
        "border": hex(p.border), "input": hex(p.input), "foreground": hex(p.fg), "muted": hex(p.muted), "dim": hex(p.dim),
        "accent": css(p.accent), "accent_foreground": css(p.on_accent), "solid": hex(p.solid), "solid_foreground": hex(p.on_solid),
        "selection": hex(p.selection), "working": css(p.working), "blocked": css(p.blocked), "done": css(p.done),
        "idle": hex(p.idle), "unknown": hex(p.dim),
    })
}

fn exec_future(
    command: String,
    args: Vec<String>,
    cwd: Option<String>,
    timeout: Duration,
) -> impl std::future::Future<Output = Result<HostValue, HostError>> + Send {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let mut cmd = Command::new(&command);
        cmd.args(&args);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        let result = (|| {
            let child = cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = done_tx.send(child.wait_with_output());
            });
            let out = done_rx.recv_timeout(timeout).map_err(|_| format!("{command} took longer than {timeout:?}"))?.map_err(|e| e.to_string())?;
            Ok::<_, String>((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned()))
        })();
        let _ = tx.send_blocking(result);
    });
    async move {
        let (code, stdout, stderr) = rx.recv().await.map_err(|_| HostError::new("the command was lost"))?.map_err(HostError::new)?;
        Ok(HostObject::new().field("code", code as f64).field("stdout", stdout).field("stderr", stderr).into())
    }
}

fn strings(v: Option<&HostValue>) -> Vec<String> {
    v.and_then(HostValue::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// A JSON value as a host value.
pub fn to_host(v: &Value) -> HostValue {
    match v {
        Value::Null => HostValue::Null,
        Value::Bool(b) => HostValue::Bool(*b),
        Value::Number(n) => HostValue::Number(n.as_f64().unwrap_or(0.)),
        Value::String(s) => HostValue::Str(s.clone()),
        Value::Array(a) => HostValue::Array(a.iter().map(to_host).collect()),
        Value::Object(o) => HostValue::Object(o.iter().map(|(k, v)| (k.clone(), to_host(v))).collect()),
    }
}

fn to_json(v: &HostValue) -> Value {
    match v {
        HostValue::Null => Value::Null,
        HostValue::Bool(b) => Value::Bool(*b),
        HostValue::Number(n) => json!(n),
        HostValue::Str(s) => Value::String(s.clone()),
        HostValue::Array(a) => Value::Array(a.iter().map(to_json).collect()),
        HostValue::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// The part of herdr's module this stands in for (the runtime checks that
/// declarations and functions match).
const DECLARATIONS: &str = r#"// Managr's stand-in for herdr-app's `herdr` module.
export interface ExecResult { code: number; stdout: string; stderr: string; }
export function appHome(): string;
export function home(): string;
export function checking(): boolean;
export function spaces(): any[];
export function focused(): any | null;
export function agents(): any[];
export function terminals(): any[];
export function theme(): Record<string, string>;
export function shared(key: string): unknown;
export function setShared(key: string, value: unknown): null;
export function run(name: string, args?: Record<string, unknown>): null;
export function exec(command: string, args?: string[], options?: { cwd?: string; on?: string | null; timeout?: number }): Promise<ExecResult>;
export function hc(args: string[]): Promise<ExecResult>;
export function readTextFile(path: string, options?: { on?: string | null }): Promise<string | null>;
export function nextCommand(): Promise<string>;
"#;

pub fn module() -> HostModule {
    HostModule::new("herdr")
        .function("appHome", |_| Ok(home().to_string_lossy().into_owned().into()))
        .function("home", |_| Ok(std::env::var("HOME").unwrap_or_default().into()))
        .function("checking", |_| Ok(HostValue::Bool(false)))
        .function("spaces", |_| Ok(to_host(&spaces(&snapshot().lock().unwrap().layout))))
        .function("focused", |_| Ok(to_host(&focused(&snapshot().lock().unwrap().layout))))
        .function("agents", |_| {
            let s = snapshot().lock().unwrap();
            Ok(to_host(&agents(&s.layout, &s.terminals)))
        })
        .function("terminals", |_| Ok(to_host(&terminals(&snapshot().lock().unwrap().terminals))))
        .function("theme", |_| Ok(to_host(&theme())))
        .function("shared", |a| Ok(to_host(&shared_file().get(a.string(0)?))))
        .function("setShared", |a| {
            shared_file().set(a.string(0)?, a.get(1).map(to_json).unwrap_or(Value::Null));
            Ok(HostValue::Null)
        })
        .function("run", |a| {
            let name = a.string(0)?.to_owned();
            let args = a.get(1).map(to_json).unwrap_or(json!({}));
            let _ = Command::new(herdr_app_path()).args(["do", &name, &args.to_string()]).spawn();
            Ok(HostValue::Null)
        })
        .async_function("exec", |a| {
            let command = a.string(0)?.to_owned();
            let opts = a.get(2).map(to_json).unwrap_or(Value::Null);
            let timeout = opts["timeout"].as_f64().map(|ms| Duration::from_millis(ms as u64)).unwrap_or(Duration::from_secs(30));
            Ok(exec_future(command, strings(a.get(1)), opts["cwd"].as_str().map(String::from), timeout))
        })
        .async_function("hc", |a| Ok(exec_future(crate::core::hc_path(), strings(a.get(0)), None, Duration::from_secs(30))))
        .async_function("readTextFile", |a| {
            let path = a.string(0)?.to_owned();
            Ok(async move {
                let path = path.strip_prefix("~/").map(|p| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(p)).unwrap_or_else(|| PathBuf::from(&path));
                Ok(std::fs::read_to_string(path).map(HostValue::from).unwrap_or(HostValue::Null))
            })
        })
        // Managr sends mods no key commands: this never answers.
        .async_function("nextCommand", |_| Ok(std::future::pending::<Result<HostValue, HostError>>()))
        .declarations(DECLARATIONS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herdrs_theme_names_keep_their_colours() {
        // As before themes, with Managr's own theme.
        let p = crate::palette::p();
        let hex = crate::mods::hex;
        let before = json!({
            "background": hex(p.column), "surface": hex(p.column), "canvas": hex(p.rail), "chrome": hex(p.rail),
            "popover": hex(p.column), "raised": hex(p.wash(0.08)), "hover": hex(p.wash(0.1)), "selected": hex(p.wash(0.16)),
            "border": hex(p.border), "input": hex(p.border), "foreground": hex(p.fg), "muted": hex(p.muted), "dim": hex(p.dim),
            "accent": "#4f8ef7", "accent_foreground": "#ffffff", "solid": hex(p.fg), "solid_foreground": hex(p.column),
            "selection": hex(p.wash(0.2)), "working": "#4f8ef7", "blocked": "#e5484d", "done": "#30a46c",
            "idle": hex(p.dim), "unknown": hex(p.dim),
        });
        assert_eq!(theme(), before);
    }

    #[test]
    fn asks_waiting_only_for_open_cards() {
        assert!(!has_waiting_ask(&Value::Null));
        assert!(!has_waiting_ask(&json!({"schema": 1, "asks": []})));
        assert!(!has_waiting_ask(&json!({"asks": [{"state": "delivered"}, {"state": "dismissed"}]})));
        for open in ["pending", "sending", "failed"] {
            assert!(has_waiting_ask(&json!({"asks": [{"state": "delivered"}, {"state": open}]})), "{open}");
        }
    }

    fn layout() -> Value {
        json!({"spaces": [
            {"id": "sp1", "name": "gogeekout", "folder": "/x", "machine": null, "active": false,
             "tabs": [{"id": "tb1", "name": "1", "active": true, "terminals": [{"terminal": "t3", "pane": "p3", "status": null, "app": null, "name": null}]}]},
            {"id": "sp2", "name": "managr", "folder": "/y", "machine": null, "active": true,
             "tabs": [{"id": "tb2", "name": "1", "active": true, "terminals": [{"terminal": "t5", "pane": "p5", "status": "working", "app": "claude-code", "name": null}]}]}
        ]})
    }

    #[test]
    fn agents_are_terminals_that_report() {
        let terms = vec![json!({"address": "t5", "title": "Fix it"})];
        let list = agents(&layout(), &terms);
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["address"], "t5");
        assert_eq!(list[0]["space_name"], "managr");
        assert_eq!(list[0]["status"], "working");
        assert_eq!(list[0]["title"], "Fix it");
        assert_eq!(list[0]["program"]["name"], "Claude Code");
    }

    #[test]
    fn focused_is_the_shown_space_and_tab() {
        let f = focused(&layout());
        assert_eq!(f["space"], "sp2");
        assert_eq!(f["tab"], "tb2");
    }

    #[test]
    fn terminals_carry_status_as_a_word() {
        let t = terminals(&[json!({"address": "t5", "status": {"state": "blocked", "app": "claude-code", "msg": "Allow Bash?"}})]);
        assert_eq!(t[0]["status"], "blocked");
        assert_eq!(t[0]["report"]["app"], "claude-code");
        assert_eq!(t[0]["report"]["msg"], "Allow Bash?");
        // `hc ls` gives only the word: still a status Asks can read.
        let t = terminals(&[json!({"address": "t5", "status": "idle", "turn": 212, "state": "live"})]);
        assert_eq!(t[0]["status"], "idle");
        assert_eq!(t[0]["report"]["state"], "idle");
        assert_eq!(t[0]["turn"], 212);
    }

    #[test]
    fn host_values_round_trip() {
        let v = json!({"a": [1.0, "b", null, true], "c": {"d": 2.5}});
        assert_eq!(to_json(&to_host(&v)), v);
    }
}
