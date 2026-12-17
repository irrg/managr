//! Per-mod permissions for mods you add (built-in ones use Managr's, see
//! privileged.rs): what such a mod does that macOS asks permission for
//! (AppleScript, browser tabs, calendar events, window pictures) runs in a
//! background helper app of that mod's own (`brokers/Managr <Title>.app` in
//! Application Support, `dev.irrg.managr.mod.<mod>`), so macOS asks for,
//! and System Settings lists, "Managr Music" rather than Managr. The
//! mod still draws in Managr (or its tile): only the call crosses over.
//!
//! The helper runs `managr --broker <mod> <pid>`: it answers on a socket
//! (`brokers/<mod>.sock`), one JSON request per line and one answer per
//! line, and quits when the process that started it does. It's started
//! with `open` (LaunchServices), so macOS charges what it does to it, not
//! to whoever started it.
//!
//! Managr answers the same requests on a socket of its own
//! (`brokers/.managr.sock`), for built-in mods running in tiles, whose
//! process isn't Managr's.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn dir() -> PathBuf {
    crate::mods::support().join("brokers")
}

fn socket(name: &str) -> PathBuf {
    dir().join(format!("{name}.sock"))
}

/// A mod name fit for a file and a bundle id.
fn safe(name: &str) -> Option<String> {
    let ok = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| name.replace('_', "-"))
}

/// Asks the mod's helper to do `request`, starting it if it isn't
/// running, waiting at most `timeout` for the answer (default 60 s).
/// Blocks; call it off the main thread.
pub fn call_within(name: &str, request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    let id = safe(name).ok_or_else(|| format!("no permissions for a mod named {name:?}"))?;
    let stream = match UnixStream::connect(socket(&id)) {
        Ok(s) => s,
        Err(_) => {
            // One caller starts it; the others find it answering.
            let _turn = crate::pin::lock_file(&dir().join(format!("{id}.start.lock")), true);
            if UnixStream::connect(socket(&id)).is_err() {
                start(name, &id)?;
            }
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                match UnixStream::connect(socket(&id)) {
                    Ok(s) => break s,
                    Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
                    Err(e) => return Err(format!("{name}'s helper didn't start: {e}")),
                }
            }
        }
    };
    exchange(stream, &request, timeout).map_err(|e| if e.is_empty() { format!("{name}'s helper gave no answer") } else { e })
}

/// Sends one request and reads its answer ("" when there was none).
fn exchange(stream: UnixStream, request: &Value, timeout: Option<Duration>) -> Result<Value, String> {
    let _ = stream.set_read_timeout(Some(timeout.unwrap_or(Duration::from_secs(60))));
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(writer, "{request}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(|e| e.to_string())?;
    let answer: Value = serde_json::from_str(&line).map_err(|_| String::new())?;
    match answer.get("error").and_then(|e| e.as_str()) {
        Some(e) => Err(e.to_string()),
        None => Ok(answer.get("ok").cloned().unwrap_or(Value::Null)),
    }
}

/// This process is Managr itself (not a tile or a helper).
static IN_MANAGR: AtomicBool = AtomicBool::new(false);

fn managr_socket() -> PathBuf {
    // A dot first: no mod's helper can have this name (`safe`).
    dir().join(".managr.sock")
}

/// Does `request` with Managr's own permissions: here when this is
/// Managr, else over Managr's socket (a built-in mod in a tile).
pub fn call_managr(request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    if IN_MANAGR.load(Ordering::SeqCst) {
        return handle_in_managr(&request);
    }
    let stream = UnixStream::connect(managr_socket()).map_err(|_| "Managr isn't running".to_string())?;
    exchange(stream, &request, timeout).map_err(|e| if e.is_empty() { "Managr gave no answer".into() } else { e })
}

/// What Managr does beyond a helper: show the Open panel for the menu
/// bar's settings file (menubar_access.rs).
fn handle_in_managr(r: &Value) -> Result<Value, String> {
    match r.get("op").and_then(|o| o.as_str()) {
        Some("allowMenuBarFile") => {
            crate::menubar_access::ask();
            Ok(Value::Null)
        }
        _ => handle(r),
    }
}

/// In Managr: answers built-in mods' tiles on Managr's socket.
pub fn serve_managr() {
    IN_MANAGR.store(true, Ordering::SeqCst);
    let path = managr_socket();
    let _ = std::fs::create_dir_all(dir());
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("managr: cannot answer tiles' calls: {e}");
            return;
        }
    };
    // Yours only.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let Ok(mut writer) = stream.try_clone() else { return };
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    // Managr never leaves over a refusal.
                    let (answer, _) = answer(&line, handle_in_managr, |_| true);
                    if writeln!(writer, "{answer}").is_err() {
                        return;
                    }
                }
            });
        }
    });
}

/// Every mod helper app made so far: (its mod's id, its name).
pub fn helpers() -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir()) else { return Vec::new() };
    let mut out: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension()? == "app").then_some(())?;
            let plist = std::fs::read_to_string(path.join("Contents/Info.plist")).ok()?;
            let id = plist.split("dev.irrg.managr.mod.").nth(1)?.split('<').next()?.to_string();
            Some((id, path.file_stem()?.to_string_lossy().into_owned()))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Asks a helper that's already running; None when it isn't (nothing is
/// started for it).
pub fn ask_running(id: &str, request: Value) -> Option<Value> {
    let stream = UnixStream::connect(socket(id)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut writer = stream.try_clone().ok()?;
    writeln!(writer, "{request}").ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    let answer: Value = serde_json::from_str(&line).ok()?;
    answer.get("ok").cloned()
}

/// Makes (or updates) the mod's helper app and starts it.
fn start(name: &str, id: &str) -> Result<(), String> {
    let managr = crate::pin::app_bundle().ok_or("cannot find Managr.app")?;
    // "Managr Calendar", never just "Calendar": macOS's prompts name it,
    // and a bare app name reads as Apple's own (or something posing as it).
    // The folder has the same name: macOS shows the folder's, not the
    // Info.plist's, when they differ.
    let title = format!("Managr {}", crate::mods::title(name).unwrap_or_else(|| name.to_string())).replace(['/', ':'], " ");
    // Not "Mods": the file system ignores case, and that's your mods folder.
    let app = crate::helper_app::helper_app("brokers", &title, &title, &format!("dev.irrg.managr.mod.{id}"), true, &managr)
        .ok_or_else(|| format!("cannot make {name}'s helper app"))?;
    let _ = std::fs::create_dir_all(dir());
    crate::helper_app::open(&["-g", "-n"], &app, &["--broker", id, &std::process::id().to_string()])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The helper: answers on its socket until the process that started it
/// is gone. One already answering: this one leaves.
pub fn run(id: &str, parent: i32) {
    // A connection to the window server, as any app has: ScreenCaptureKit
    // (window pictures) asserts on one and aborts without it. Made by
    // setting NSApplication up; it's never run (no windows, no Dock icon).
    unsafe {
        let _: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NSApplication), sharedApplication];
    }
    let path = socket(id);
    // One helper per mod: the one holding this lock (for its whole life).
    // A second leaves before touching the socket, so it can't later remove
    // the live one's.
    let Some(only) = crate::pin::lock_file(&dir().join(format!("{id}.run.lock")), false) else {
        return;
    };
    std::mem::forget(only);
    let _ = std::fs::create_dir_all(dir());
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("managr: {id}'s helper cannot listen: {e}");
            return;
        }
    };
    // Yours only.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if unsafe { kill(parent, 0) } != 0 {
                std::process::exit(0);
            }
        }
    });
    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || serve(stream));
    }
}

fn serve(stream: UnixStream) {
    let Ok(mut writer) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let (answer, refused) = answer(&line, handle, has_permission);
        if writeln!(writer, "{answer}").is_err() {
            return;
        }
        if refused {
            std::process::exit(0);
        }
    }
}

/// Whether this helper has the permission an op needs (true for ops that
/// need none).
fn has_permission(op: &str) -> bool {
    match op {
        "windowImage" => crate::capture::allowed(),
        "menuBarItems" | "pressItem" | "itemMenu" | "runMenuEntry" => crate::menubar_items::trusted(),
        _ => true,
    }
}

/// The answer to one request line, and whether the helper should leave
/// after sending it.
fn answer(line: &str, handle: impl Fn(&Value) -> Result<Value, String>, allowed: impl Fn(&str) -> bool) -> (Value, bool) {
    match serde_json::from_str::<Value>(line) {
        Ok(request) => match handle(&request) {
            Ok(v) => (json!({ "ok": v }), false),
            Err(e) => {
                // Refused for want of a permission (Screen Recording for a
                // window picture, Accessibility for the menu bar): macOS
                // applies it only when an app starts, so this one leaves
                // and the next request starts one that has it.
                let refused = !allowed(request.get("op").and_then(|o| o.as_str()).unwrap_or_default());
                (json!({ "error": e }), refused)
            }
        },
        Err(e) => (json!({ "error": e.to_string() }), false),
    }
}

/// One request, done here (in the helper or Managr, with its permissions).
fn handle(r: &Value) -> Result<Value, String> {
    let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let n = |k: &str| r.get(k).and_then(|v| v.as_f64()).unwrap_or_default();
    match s("op").as_str() {
        "appleScript" => crate::tabs::script_text(&s("source")).map(Value::from),
        "tabs" => {
            let bundle = s("bundle");
            if !crate::tabs::is_browser(&bundle) {
                return Ok(Value::Null);
            }
            let list = crate::tabs::list(&bundle)?;
            Ok(Value::Array(
                list.into_iter()
                    .map(|t| json!({"window": t.window, "index": t.index, "title": t.title, "url": t.url, "active": t.active}))
                    .collect(),
            ))
        }
        "focusTab" => {
            let tab = crate::tabs::Tab { window: n("window") as usize, index: n("index") as usize, title: String::new(), url: String::new(), active: false };
            crate::tabs::focus(&s("bundle"), &tab);
            Ok(Value::Null)
        }
        "events" => crate::calendar::events(n("from"), n("to")).map(|list| serde_json::to_value(list).unwrap_or_default()),
        "windowImage" => {
            // The picture as a file Managr reads and removes.
            let png = crate::capture::png(n("id") as u32, n("maxWidth"))?;
            let file = dir().join(format!("{}-{}.png", std::process::id(), n("id") as u32));
            std::fs::write(&file, &png).map_err(|e| e.to_string())?;
            Ok(Value::from(file.to_string_lossy().into_owned()))
        }
        // Menu bar items (macOS 27), through Accessibility.
        "menuBarItems" => crate::menubar_items::items(),
        "pressItem" => crate::menubar_items::press_item(&s("id")),
        "itemMenu" => crate::menubar_items::item_menu(&s("id")),
        "runMenuEntry" => {
            let path: Vec<usize> = r.get("path").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|x| x.as_u64().map(|n| n as usize)).collect();
            crate::menubar_items::run_entry(&s("id"), &path)
        }
        // What macOS has decided for this helper (its own permissions).
        "permissions" => Ok(Value::Array(crate::permissions::decided())),
        other => Err(format!("no such request: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_names_fit_for_files() {
        for bad in ["", "../x", "a/b", ".x"] {
            assert_eq!(safe(bad), None, "{bad:?}");
        }
        assert_eq!(safe("music").as_deref(), Some("music"));
        assert_eq!(safe("my_mod").as_deref(), Some("my-mod"));
    }

    #[test]
    fn requests_that_stay_off_macos() {
        assert!(handle(&json!({ "op": "nope" })).unwrap_err().contains("no such request"));
        assert_eq!(handle(&json!({ "op": "tabs", "bundle": "com.example.notabrowser" })), Ok(Value::Null));
    }

    #[test]
    fn answers_to_lines() {
        let fail = |_: &Value| -> Result<Value, String> { Err("no".into()) };
        let ok = |_: &Value| -> Result<Value, String> { Ok(json!(1)) };
        let lacks = |op: &str| op != "windowImage" && op != "itemMenu";
        let (a, exit) = answer("not json", ok, |_| true);
        assert!(a["error"].is_string() && !exit);
        assert_eq!(answer("{}", ok, |_| true), (json!({ "ok": 1 }), false));
        assert_eq!(answer(r#"{"op":"tabs"}"#, fail, lacks), (json!({ "error": "no" }), false));
        // Refused for want of a permission: the helper leaves.
        assert_eq!(answer(r#"{"op":"windowImage"}"#, fail, lacks), (json!({ "error": "no" }), true));
        assert!(answer(r#"{"op":"itemMenu"}"#, fail, lacks).1);
        assert!(!answer(r#"{"op":"windowImage"}"#, fail, |_| true).1);
        // A permission's lack doesn't matter when the op worked.
        assert!(!answer(r#"{"op":"itemMenu"}"#, ok, lacks).1);
    }
}
