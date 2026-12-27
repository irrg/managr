//! The signal bus: anything that can run a command or open a socket tells
//! Managr what wants you. A signal (docs/signal-format.md, plus `app` and
//! `settle`) is one thing that wants attention and the actions that deal
//! with it.
//!
//! Managr listens on `bus.sock` in its Application Support folder, which
//! only you can open. One JSON message per line, each answered with one line:
//! `{"op":"put","signal":{…}}`, `{"op":"done","source":…,"id":…}`,
//! `{"op":"dismiss","source":…,"id":…}`, `{"op":"list"}`, and
//! `{"op":"watch"}`, which then streams every change. `managr signal`
//! sends them from a shell. `{"op":"shot"}` answers `managr shot`, and only
//! it, once shots are on (shot.rs). Live signals and dismissals are kept in
//! `~/.config/managr/signals.json`, so a relaunch keeps them.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value, json};

/// Where Managr listens.
pub fn socket_path() -> PathBuf {
    crate::mods::support().join("bus.sock")
}

fn file() -> PathBuf {
    crate::paths::config().join("signals.json")
}

/// Live signals by key (`source:id`), and what you dismissed: the `updated`
/// each was at, so a newer send shows it again.
#[derive(Default)]
struct Store {
    signals: BTreeMap<String, Value>,
    dismissed: BTreeMap<String, String>,
}

fn key(source: &str, id: &str) -> String {
    // A source has no colon, so this can't collide.
    format!("{source}:{id}")
}

impl Store {
    fn load(text: &str) -> Store {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let mut store = Store::default();
        for s in v.get("signals").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(source), Some(id)) = (s.get("source").and_then(Value::as_str), s.get("id").and_then(Value::as_str)) {
                store.signals.insert(key(source, id), s.clone());
            }
        }
        for (k, at) in v.get("dismissed").and_then(Value::as_object).into_iter().flatten() {
            if let Some(at) = at.as_str() {
                store.dismissed.insert(k.clone(), at.to_owned());
            }
        }
        store
    }

    fn to_json(&self) -> Value {
        json!({ "signals": self.signals.values().collect::<Vec<_>>(), "dismissed": self.dismissed })
    }

    /// Signals you haven't dismissed since they last changed, most urgent
    /// first, then newest.
    fn live(&self) -> Vec<Value> {
        let mut list: Vec<Value> = self
            .signals
            .iter()
            .filter(|(k, s)| match self.dismissed.get(*k) {
                Some(at) => updated(s) > at.as_str(),
                None => true,
            })
            .map(|(_, s)| s.clone())
            .collect();
        list.sort_by(|a, b| rank(b).cmp(&rank(a)).then_with(|| updated(b).cmp(updated(a))));
        list
    }

    /// Clears the signals of `app` that settle when you look at it. Returns
    /// whether any did.
    fn settle(&mut self, app: &str) -> bool {
        let before = self.signals.len();
        self.signals.retain(|_, s| {
            !(s.get("app").and_then(Value::as_str) == Some(app) && s.get("settle").and_then(Value::as_str) == Some("on-focus"))
        });
        let gone = before != self.signals.len();
        let live: Vec<&String> = self.signals.keys().collect();
        let keep: std::collections::BTreeSet<String> = live.into_iter().cloned().collect();
        self.dismissed.retain(|k, _| keep.contains(k));
        gone
    }

    /// Answers one message. Returns the reply and whether the store changed.
    fn handle(&mut self, msg: &Value, now: &str) -> (Value, bool) {
        let target = || -> Result<String, String> {
            let source = msg.get("source").and_then(Value::as_str).ok_or("needs a source")?;
            let id = msg.get("id").and_then(Value::as_str).ok_or("needs an id")?;
            Ok(key(source, id))
        };
        let result = match msg.get("op").and_then(Value::as_str) {
            Some("put") => match msg.get("signal").ok_or_else(|| "needs a signal".to_owned()).and_then(|s| complete(s, now)) {
                Ok(signal) => {
                    let k = key(signal["source"].as_str().unwrap_or_default(), signal["id"].as_str().unwrap_or_default());
                    self.signals.insert(k, signal);
                    Ok((json!({ "ok": true }), true))
                }
                Err(e) => Err(e),
            },
            Some("done") => target().map(|k| {
                let changed = self.signals.remove(&k).is_some() | self.dismissed.remove(&k).is_some();
                (json!({ "ok": true }), changed)
            }),
            Some("dismiss") => target().and_then(|k| {
                let at = self.signals.get(&k).map(|s| updated(s).to_owned()).ok_or("no such signal")?;
                self.dismissed.insert(k, at);
                Ok((json!({ "ok": true }), true))
            }),
            Some("list") => Ok((json!({ "ok": true, "signals": self.live() }), false)),
            Some(op) => Err(format!("unknown op {op:?}")),
            None => Err("needs an op".to_owned()),
        };
        result.unwrap_or_else(|e| (json!({ "error": e }), false))
    }
}

fn updated(s: &Value) -> &str {
    s.get("updated").and_then(Value::as_str).unwrap_or_default()
}

fn rank(s: &Value) -> u8 {
    match s.get("urgency").and_then(Value::as_str) {
        Some("high") => 2,
        Some("low") => 0,
        _ => 1,
    }
}

/// Checks a signal and fills in what the sender may leave out: the version,
/// and `created`/`updated` as now.
fn complete(signal: &Value, now: &str) -> Result<Value, String> {
    let mut s: Map<String, Value> = signal.as_object().cloned().ok_or("a signal is a JSON object")?;
    let text = |k: &str| s.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_owned);
    let source = text("source").ok_or("needs a source")?;
    let valid_source = source.len() <= 12
        && source.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !source.starts_with('-');
    if !valid_source {
        return Err(format!("source {source:?}: 1 to 12 of a-z, 0-9 and -, not starting with -"));
    }
    text("id").ok_or("needs an id")?;
    text("kind").ok_or("needs a kind")?;
    text("title").ok_or("needs a title")?;
    if let Some(u) = s.get("urgency")
        && !matches!(u.as_str(), Some("low" | "normal" | "high"))
    {
        return Err("urgency is low, normal or high".to_owned());
    }
    if let Some(a) = s.get("actions")
        && !a.is_array()
    {
        return Err("actions is a list".to_owned());
    }
    s.insert("v".into(), json!(1));
    s.entry("created").or_insert_with(|| json!(now));
    s.insert("updated".into(), s.get("updated").cloned().unwrap_or_else(|| json!(now)));
    Ok(Value::Object(s))
}

/// Now in ISO 8601, UTC, to the second.
fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    iso(secs)
}

fn iso(secs: u64) -> String {
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Days since 1970 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

// The app's store, who is watching it, and a number that moves with every
// change (the rail redraws when it does).

struct Bus {
    store: Store,
    watchers: Vec<UnixStream>,
}

fn bus() -> &'static Mutex<Bus> {
    static BUS: OnceLock<Mutex<Bus>> = OnceLock::new();
    BUS.get_or_init(|| {
        let store = std::fs::read_to_string(file()).map(|t| Store::load(&t)).unwrap_or_default();
        Mutex::new(Bus { store, watchers: Vec::new() })
    })
}

/// Answers a message as the socket would.
pub fn send(msg: &Value) -> Value {
    let mut bus = bus().lock().unwrap();
    let (reply, changed) = bus.store.handle(msg, &now());
    if changed {
        publish(&mut bus, msg);
    }
    reply
}

/// You looked at `app`: its signals that settle on focus are done.
pub fn settle(app: &str) {
    let mut bus = bus().lock().unwrap();
    if bus.store.settle(app) {
        publish(&mut bus, &json!({ "op": "settle", "app": app }));
    }
}

/// After a change: saved, and told to whoever watches.
fn publish(bus: &mut Bus, change: &Value) {
    let text = bus.store.to_json().to_string();
    if let Err(e) = crate::settings::write_atomic(&file(), &text) {
        eprintln!("managr: cannot save signals: {e}");
    }
    let line = format!("{}\n", json!({ "changed": change, "signals": bus.store.live() }));
    bus.watchers.retain_mut(|w| w.write_all(line.as_bytes()).is_ok());
}

/// The live signals.
pub fn live() -> Vec<Value> {
    bus().lock().unwrap().store.live()
}

/// Runs a signal's first action: opens its URL, brings its app forward,
/// focuses its herdr pane, or runs its command.
pub fn act(source: &str, id: &str) {
    let signal = bus().lock().unwrap().store.signals.get(&key(source, id)).cloned();
    let Some(action) = signal.as_ref().and_then(|s| s.get("actions")).and_then(|a| a.get(0)) else {
        return;
    };
    let field = |k: &str| action.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let spawned = match action.get("type").and_then(Value::as_str) {
        Some("open-url") => std::process::Command::new("/usr/bin/open").arg(field("url")).spawn(),
        Some("focus-app") => {
            let app = signal.as_ref().and_then(|s| s.get("app")).and_then(Value::as_str).unwrap_or_default().to_owned();
            std::process::Command::new("/usr/bin/open").args(["-b", &app]).spawn()
        }
        Some("focus-pane") => {
            crate::herdr_compat::focus_pane(&field("terminal"));
            return;
        }
        Some("run") => {
            let argv: Vec<String> = action.get("argv").and_then(Value::as_array).into_iter().flatten().filter_map(|a| a.as_str().map(str::to_owned)).collect();
            match argv.split_first() {
                Some((cmd, args)) => std::process::Command::new(cmd).args(args).spawn(),
                None => return,
            }
        }
        _ => return,
    };
    if let Err(e) = spawned {
        eprintln!("managr: signal action failed: {e}");
    }
}

/// Listens on the socket, each connection on its own thread. Does nothing if
/// another Managr is already listening.
pub fn serve() {
    let path = socket_path();
    if UnixStream::connect(&path).is_ok() {
        eprintln!("managr: another Managr is listening on {}", path.display());
        return;
    }
    let _ = std::fs::remove_file(&path);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("managr: cannot listen on {}: {e}", path.display());
            return;
        }
    };
    use std::os::unix::fs::PermissionsExt;
    if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
        eprintln!("managr: cannot make the bus private: {e}");
        return;
    }
    // Live signals reach the rail before anything is sent.
    let _ = bus();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || connection(stream));
        }
    });
}

fn connection(stream: UnixStream) {
    let Ok(mut out) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) if msg.get("op").and_then(Value::as_str) == Some("watch") => match out.try_clone() {
                Ok(w) => {
                    bus().lock().unwrap().watchers.push(w);
                    json!({ "ok": true, "signals": live() })
                }
                Err(e) => json!({ "error": e.to_string() }),
            },
            // A picture of Managr's windows: only for Managr's own program
            // (`managr shot`), since what Managr draws is yours to see, and
            // only once you've turned shots on (decision 0047): anything
            // running as you can run that program.
            Ok(msg) if msg.get("op").and_then(Value::as_str) == Some("shot") => match crate::broker::caller_is_managr(&out) {
                Ok(_) if !crate::shot::allowed() => {
                    eprintln!("managr: refused a shot: shots are off");
                    json!({ "error": crate::shot::OFF })
                }
                Ok(pid) => {
                    let answer = crate::shot::ask(&msg);
                    if answer.get("error").is_none() {
                        let windows: Vec<&str> = answer["windows"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                        let from = calling_app_of(pid).map(|app| format!(", run from {app}")).unwrap_or_default();
                        eprintln!("managr: served a shot of {} to the managr command (pid {pid}{from})", windows.join(", "));
                    }
                    answer
                }
                Err(e) => {
                    eprintln!("managr: refused a shot: {e}");
                    json!({ "error": format!("only the managr command may ask for a shot ({e})") })
                }
            },
            Ok(msg) => send(&msg),
            Err(e) => json!({ "error": format!("not JSON: {e}") }),
        };
        if writeln!(out, "{reply}").is_err() {
            return;
        }
    }
}

/// The app a command runs inside: up its parent processes to the first one
/// whose program lives in an app bundle, as that bundle's id. A shell in a
/// herdr terminal descends from herdr-core's own bundle, so that counts as
/// Herdr. None when nothing above is an app (launchd started it).
pub fn calling_app() -> Option<String> {
    calling_app_of(std::process::id() as libc::c_int)
}

/// The app process `pid` runs inside, as calling_app says it for this one.
pub fn calling_app_of(mut pid: libc::c_int) -> Option<String> {
    for _ in 0..32 {
        pid = parent(pid)?;
        if pid <= 1 {
            return None;
        }
        if let Some(bundle) = program(pid).as_deref().and_then(outer_bundle)
            && let Some(id) = bundle_id(bundle)
        {
            return Some(as_shown(&id).to_owned());
        }
    }
    None
}

/// What the rail shows for a bundle id: herdr's core is Herdr.
fn as_shown(id: &str) -> &str {
    if id == "dev.herdr.core" { HERDR } else { id }
}

const HERDR: &str = "dev.herdr.app";

fn parent(pid: libc::c_int) -> Option<libc::c_int> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: proc_pidinfo writes at most `size` bytes into `info`.
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    (n == size).then_some(info.pbi_ppid as libc::c_int)
}

fn program(pid: libc::c_int) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: proc_pidpath writes at most the buffer's length.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The outermost app bundle a program sits in: `/Applications/Claude.app`
/// for a helper deep inside it. None for a program outside any app.
fn outer_bundle(path: &str) -> Option<&str> {
    let end = path.find(".app/")?;
    Some(&path[..end + 4])
}

fn bundle_id(bundle: &str) -> Option<String> {
    use objc2_foundation::{NSBundle, NSString};
    let b = NSBundle::bundleWithPath(&NSString::from_str(bundle))?;
    b.bundleIdentifier().map(|id| id.to_string())
}

/// The bus message a Claude Code hook event becomes (the JSON Claude Code
/// passes the hook on stdin), sent from inside `app`. Waiting for you is a
/// question; your next prompt or a tool running means it's moving again;
/// finished clears once you look at its app. Agents in herdr send nothing:
/// herdr reports them itself.
fn hook_message(event: &Value, app: Option<&str>) -> Option<Value> {
    if app == Some(HERDR) {
        return None;
    }
    let session = event.get("session_id").and_then(Value::as_str)?;
    let folder = event
        .get("cwd")
        .and_then(Value::as_str)
        .and_then(|c| std::path::Path::new(c).file_name())
        .map(|f| f.to_string_lossy().into_owned());
    let signal = |kind: &str, title: String, urgency: &str| {
        let mut s = json!({ "source": "claude", "id": session, "kind": kind, "title": title, "urgency": urgency });
        if let Some(f) = &folder {
            s["detail"] = json!(f);
        }
        if let Some(a) = app {
            s["app"] = json!(a);
            s["actions"] = json!([{ "type": "focus-app", "label": "Open" }]);
        }
        s
    };
    match event.get("hook_event_name").and_then(Value::as_str)? {
        "Notification" => {
            let message = event.get("message").and_then(Value::as_str).unwrap_or("Claude Code is waiting for you");
            Some(json!({ "op": "put", "signal": signal("question", message.to_owned(), "high") }))
        }
        "Stop" => {
            let mut s = signal("finished", "Claude Code finished".to_owned(), "normal");
            s["settle"] = json!("on-focus");
            Some(json!({ "op": "put", "signal": s }))
        }
        "UserPromptSubmit" | "PostToolUse" | "SessionEnd" => Some(json!({ "op": "done", "source": "claude", "id": session })),
        _ => None,
    }
}

/// `managr signal put|done|ls`: talks to the running Managr. Returns
/// the exit code.
pub fn command(args: &[String]) -> i32 {
    match run_command(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("managr signal: {e}");
            1
        }
    }
}

const USAGE: &str = "usage:
  managr signal put --source S --id I --kind K --title T [--detail D] [--urgency low|normal|high] [--app BUNDLE_ID] [--url URL]
  managr signal put < signal.json
  managr signal done --source S --id I
  managr signal ls [--json]
  managr signal hook   (as a Claude Code hook: reads the hook's JSON on stdin)

put fills in --app with the app it runs inside (the terminal); --no-app sends
a signal that belongs to no app.";

fn run_command(args: &[String]) -> Result<(), String> {
    let (verb, rest) = args.split_first().ok_or(USAGE)?;
    let mut flags: BTreeMap<String, String> = BTreeMap::new();
    let mut json_out = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.strip_prefix("--") {
            Some("json") => json_out = true,
            Some("no-app") => {
                flags.insert("no-app".to_owned(), String::new());
            }
            Some(name) => {
                let value = it.next().ok_or(format!("--{name} needs a value"))?;
                flags.insert(name.to_owned(), value.clone());
            }
            None => return Err(format!("unexpected {a:?}\n{USAGE}")),
        }
    }
    let no_app = flags.remove("no-app").is_some();
    let msg = match verb.as_str() {
        // A hook never fails Claude Code: nothing to send, or no Managr
        // running, is quietly fine.
        "hook" => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            let event: Value = serde_json::from_str(&text).unwrap_or_default();
            if let Some(msg) = hook_message(&event, calling_app().as_deref()) {
                let _ = request(&msg);
            }
            return Ok(());
        }
        "put" if flags.is_empty() => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
            let mut signal: Value = serde_json::from_str(&text).map_err(|e| format!("stdin is not a JSON signal: {e}"))?;
            // Only when the signal doesn't say: `"app": null` means no app.
            if !no_app
                && let Some(obj) = signal.as_object_mut()
                && !obj.contains_key("app")
                && let Some(app) = calling_app()
            {
                obj.insert("app".into(), json!(app));
            }
            json!({ "op": "put", "signal": signal })
        }
        "put" => {
            let mut s = Map::new();
            for k in ["source", "id", "kind", "title", "detail", "urgency", "app"] {
                if let Some(v) = flags.remove(k) {
                    s.insert(k.into(), json!(v));
                }
            }
            if !no_app
                && !s.contains_key("app")
                && let Some(app) = calling_app()
            {
                s.insert("app".into(), json!(app));
            }
            if let Some(url) = flags.remove("url") {
                s.insert("actions".into(), json!([{ "type": "open-url", "url": url }]));
            }
            if let Some(k) = flags.keys().next() {
                return Err(format!("unknown flag --{k}\n{USAGE}"));
            }
            json!({ "op": "put", "signal": s })
        }
        "done" => json!({ "op": "done", "source": flags.get("source"), "id": flags.get("id") }),
        "ls" => json!({ "op": "list" }),
        _ => return Err(USAGE.to_owned()),
    };
    let reply = request(&msg)?;
    if verb == "ls" {
        let list = reply.get("signals").cloned().unwrap_or_default();
        if json_out {
            println!("{list}");
        } else {
            for s in list.as_array().into_iter().flatten() {
                let f = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("");
                let app = if f("app").is_empty() { "no app".to_owned() } else { f("app").to_owned() };
                println!("{}/{}  {}  {}  ({app})", f("source"), f("id"), s.get("urgency").and_then(Value::as_str).unwrap_or("normal"), f("title"));
            }
        }
    }
    Ok(())
}

/// Sends one message to the running Managr and returns its reply.
fn request(msg: &Value) -> Result<Value, String> {
    let mut stream = UnixStream::connect(socket_path()).map_err(|_| "Managr isn't running (no bus to send to)".to_owned())?;
    writeln!(stream, "{msg}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&line).map_err(|_| format!("odd reply: {line}"))?;
    match reply.get("error").and_then(Value::as_str) {
        Some(e) => Err(e.to_owned()),
        None => Ok(reply),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-14T12:00:00Z";

    fn put(store: &mut Store, signal: Value) -> Value {
        store.handle(&json!({ "op": "put", "signal": signal }), NOW).0
    }

    #[test]
    fn put_fills_in_and_lists() {
        let mut s = Store::default();
        assert_eq!(put(&mut s, json!({"source":"test","id":"a","kind":"question","title":"Hi"})), json!({"ok":true}));
        let live = s.live();
        assert_eq!(live.len(), 1);
        assert_eq!(live[0]["v"], 1);
        assert_eq!(live[0]["created"], NOW);
        assert_eq!(live[0]["updated"], NOW);
    }

    #[test]
    fn put_refuses_what_the_format_doesnt_allow() {
        let mut s = Store::default();
        for (signal, error) in [
            (json!({"source":"Test","id":"a","kind":"k","title":"t"}), "source"),
            (json!({"source":"a-very-long-source","id":"a","kind":"k","title":"t"}), "source"),
            (json!({"source":"test","kind":"k","title":"t"}), "needs an id"),
            (json!({"source":"test","id":"a","kind":"k","title":""}), "needs a title"),
            (json!({"source":"test","id":"a","kind":"k","title":"t","urgency":"urgent"}), "urgency"),
            (json!("text"), "object"),
        ] {
            let reply = put(&mut s, signal);
            assert!(reply["error"].as_str().unwrap().contains(error), "{reply}");
        }
        assert!(s.live().is_empty());
    }

    #[test]
    fn same_source_and_id_replaces() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"one"}));
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"two"}));
        assert_eq!(s.live().len(), 1);
        assert_eq!(s.live()[0]["title"], "two");
    }

    #[test]
    fn dismissed_stays_hidden_until_sent_again_newer() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"t","updated":"2026-12-14T10:00:00Z"}));
        s.handle(&json!({"op":"dismiss","source":"test","id":"a"}), NOW);
        assert!(s.live().is_empty());
        // The same update again: still dismissed.
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"t","updated":"2026-12-14T10:00:00Z"}));
        assert!(s.live().is_empty());
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"t","updated":"2026-12-14T11:00:00Z"}));
        assert_eq!(s.live().len(), 1);
    }

    #[test]
    fn done_removes_and_forgets_the_dismissal() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"t"}));
        s.handle(&json!({"op":"dismiss","source":"test","id":"a"}), NOW);
        let (_, changed) = s.handle(&json!({"op":"done","source":"test","id":"a"}), NOW);
        assert!(changed);
        assert!(s.signals.is_empty() && s.dismissed.is_empty());
    }

    #[test]
    fn most_urgent_first_then_newest() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"t","id":"old","kind":"k","title":"t","updated":"2026-12-14T09:00:00Z"}));
        put(&mut s, json!({"source":"t","id":"new","kind":"k","title":"t","updated":"2026-12-14T10:00:00Z"}));
        put(&mut s, json!({"source":"t","id":"high","kind":"k","title":"t","urgency":"high","updated":"2026-12-14T08:00:00Z"}));
        let ids: Vec<String> = s.live().iter().map(|v| v["id"].as_str().unwrap().to_owned()).collect();
        assert_eq!(ids, ["high", "new", "old"]);
    }

    #[test]
    fn saved_and_loaded() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"test","id":"a","kind":"k","title":"t"}));
        put(&mut s, json!({"source":"test","id":"b","kind":"k","title":"t"}));
        s.handle(&json!({"op":"dismiss","source":"test","id":"b"}), NOW);
        let back = Store::load(&s.to_json().to_string());
        assert_eq!(back.live().len(), 1);
        assert_eq!(back.dismissed.len(), 1);
    }

    #[test]
    fn focusing_an_app_settles_only_its_on_focus_signals() {
        let mut s = Store::default();
        put(&mut s, json!({"source":"t","id":"done","kind":"finished","title":"t","app":"a","settle":"on-focus"}));
        put(&mut s, json!({"source":"t","id":"ask","kind":"question","title":"t","app":"a"}));
        put(&mut s, json!({"source":"t","id":"other","kind":"finished","title":"t","app":"b","settle":"on-focus"}));
        assert!(s.settle("a"));
        let ids: Vec<String> = s.live().iter().map(|v| v["id"].as_str().unwrap().to_owned()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"ask".to_owned()) && ids.contains(&"other".to_owned()));
        assert!(!s.settle("a"));
    }

    #[test]
    fn outermost_app_bundle() {
        assert_eq!(outer_bundle("/Applications/Claude.app/Contents/Helpers/disclaimer"), Some("/Applications/Claude.app"));
        assert_eq!(
            outer_bundle("/Applications/Herdr.app/Contents/Frameworks/Helper.app/Contents/MacOS/helper"),
            Some("/Applications/Herdr.app")
        );
        assert_eq!(outer_bundle("/bin/zsh"), None);
        assert_eq!(as_shown("dev.herdr.core"), "dev.herdr.app");
        assert_eq!(as_shown("com.mitchellh.ghostty"), "com.mitchellh.ghostty");
    }

    #[test]
    fn claude_code_hooks() {
        let ev = |name: &str| json!({"hook_event_name": name, "session_id": "s1", "cwd": "/Users/me/src/managr", "message": "Claude needs your permission to use Bash"});
        let q = hook_message(&ev("Notification"), Some("com.mitchellh.ghostty")).unwrap();
        assert_eq!(q["op"], "put");
        assert_eq!(q["signal"]["kind"], "question");
        assert_eq!(q["signal"]["urgency"], "high");
        assert_eq!(q["signal"]["title"], "Claude needs your permission to use Bash");
        assert_eq!(q["signal"]["detail"], "managr");
        assert_eq!(q["signal"]["app"], "com.mitchellh.ghostty");
        assert_eq!(q["signal"]["actions"][0]["type"], "focus-app");
        let done = hook_message(&ev("Stop"), Some("com.mitchellh.ghostty")).unwrap();
        assert_eq!(done["signal"]["kind"], "finished");
        assert_eq!(done["signal"]["settle"], "on-focus");
        for moving in ["UserPromptSubmit", "PostToolUse", "SessionEnd"] {
            assert_eq!(hook_message(&ev(moving), None).unwrap(), json!({"op":"done","source":"claude","id":"s1"}));
        }
        // In herdr: herdr reports the agent itself.
        assert_eq!(hook_message(&ev("Notification"), Some("dev.herdr.app")), None);
        // Unknown events and events without a session send nothing.
        assert_eq!(hook_message(&ev("PreCompact"), None), None);
        assert_eq!(hook_message(&json!({"hook_event_name": "Stop"}), None), None);
        // Without an app it's still sent, as a signal for the gear.
        let orphan = hook_message(&ev("Notification"), None).unwrap();
        assert!(orphan["signal"].get("app").is_none() && orphan["signal"].get("actions").is_none());
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_797_206_400), "2026-12-14T00:00:00Z");
        assert_eq!(iso(951_825_600), "2000-02-29T12:00:00Z");
    }
}
