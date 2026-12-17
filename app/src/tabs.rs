//! Browser tabs, read and focused with Apple Events sent from inside Managr
//! (NSAppleScript on one dedicated thread; scripting isn't safe to run from
//! several threads at once). macOS asks once per browser before letting
//! Managr script it.
//!
//! Each property is read for every tab at once ("title of every tab of every
//! window"): one request per tab takes close to a minute for a few hundred.

use std::sync::OnceLock;
use std::sync::mpsc;

use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Safari,
    Chromium,
    Dia,
}

fn kind(bundle: &str) -> Option<Kind> {
    match bundle {
        "com.apple.Safari" | "com.apple.SafariTechnologyPreview" => Some(Kind::Safari),
        "company.thebrowser.dia" => Some(Kind::Dia),
        "com.google.Chrome" | "company.thebrowser.Browser" | "com.brave.Browser" | "com.microsoft.edgemac"
        | "com.vivaldi.Vivaldi" => Some(Kind::Chromium),
        _ => None,
    }
}

/// Every browser Managr reads tabs from (all of `kind`'s).
#[cfg(test)]
pub const BROWSERS: &[&str] = &[
    "com.apple.Safari",
    "com.apple.SafariTechnologyPreview",
    "company.thebrowser.dia",
    "com.google.Chrome",
    "company.thebrowser.Browser",
    "com.brave.Browser",
    "com.microsoft.edgemac",
    "com.vivaldi.Vivaldi",
];

pub fn is_browser(bundle: &str) -> bool {
    kind(bundle).is_some()
}

#[derive(Clone)]
pub struct Tab {
    pub window: usize,
    pub index: usize,
    pub title: String,
    pub url: String,
    pub active: bool,
}

enum Job {
    List(String, mpsc::Sender<Result<Vec<Tab>, String>>),
    Run(String),
    /// Runs a script and sends back its result as text.
    Text(String, mpsc::Sender<Result<String, String>>),
}

fn worker() -> &'static mpsc::Sender<Job> {
    static TX: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("managr-scripting".into())
            .spawn(move || {
                for job in rx {
                    objc2::rc::autoreleasepool(|_| match job {
                        Job::List(bundle, reply) => {
                            let _ = reply.send(read(&bundle));
                        }
                        Job::Text(source, reply) => {
                            let _ = reply.send(run(&source).map(|r| unsafe {
                                let text: *mut AnyObject = msg_send![r, stringValue];
                                string_of(text)
                            }));
                        }
                        Job::Run(source) => {
                            if let Err(e) = run(&source) {
                                eprintln!("managr: script failed: {e}");
                            }
                        }
                    });
                }
            })
            .expect("cannot start the scripting thread");
        tx
    })
}

/// Every tab in every window. Blocks while the browser answers; call it off
/// the main thread.
pub fn list(bundle: &str) -> Result<Vec<Tab>, String> {
    let (tx, rx) = mpsc::channel();
    worker().send(Job::List(bundle.to_string(), tx)).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// Runs AppleScript on the scripting thread and returns its result as text
/// (empty when it has none). Blocks; call it off the main thread.
pub fn script_text(source: &str) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    worker().send(Job::Text(source.to_string(), tx)).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// Brings a tab (and its window) to the front.
pub fn focus(bundle: &str, tab: &Tab) {
    if let Some(script) = focus_script(bundle, tab) {
        let _ = worker().send(Job::Run(script));
    }
}

/// The AppleScript that brings a tab to the front.
fn focus_script(bundle: &str, tab: &Tab) -> Option<String> {
    let kind = kind(bundle)?;
    let (w, t) = (tab.window + 1, tab.index + 1);
    let body = match kind {
        Kind::Safari => format!("set current tab of window {w} to tab {t} of window {w}\n  set index of window {w} to 1"),
        Kind::Chromium => format!("set active tab index of window {w} to {t}\n  set index of window {w} to 1"),
        Kind::Dia => format!("focus tab {t} of window {w}"),
    };
    Some(format!("tell application id {bundle:?}\n  {body}\n  activate\nend tell"))
}

/// Which tab (0-based) is active, from a 1-based index (Safari, Chromium).
fn from_one_based(i: i32) -> Option<usize> {
    usize::try_from(i - 1).ok()
}

/// Which tab is active, from the active tab's id and every tab's id (Dia).
fn by_id(active: Option<&str>, ids: &[Option<String>]) -> Option<usize> {
    let active = active?;
    ids.iter().position(|id| id.as_deref() == Some(active))
}

fn running(bundle: &str) -> bool {
    unsafe {
        let id = NSString::from_str(bundle);
        let apps: *mut AnyObject =
            msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        n > 0
    }
}

fn read(bundle: &str) -> Result<Vec<Tab>, String> {
    let kind = kind(bundle).ok_or("not a browser")?;
    // Asking a browser that isn't running would launch it.
    if !running(bundle) {
        return Ok(Vec::new());
    }
    let (titles, active) = match kind {
        Kind::Safari => ("name of every tab of every window", "index of current tab of every window"),
        Kind::Chromium => ("title of every tab of every window", "active tab index of every window"),
        Kind::Dia => ("title of every tab of every window", "id of active tab of every window"),
    };
    // Separate requests in one script: Dia times out on several properties
    // asked for in a single list.
    let ids = if kind == Kind::Dia { "id of every tab of every window" } else { "{}" };
    let source = format!(
        "tell application id {bundle:?}\n  set a to {titles}\n  set b to URL of every tab of every window\n  set c to {active}\n  set d to {ids}\n  return {{a, b, c, d}}\nend tell"
    );
    let result = run(&source)?;
    unsafe {
        let titles = item(result, 1);
        let urls = item(result, 2);
        let active = item(result, 3);
        let tab_ids = if kind == Kind::Dia { item(result, 4) } else { std::ptr::null_mut() };
        let mut out = Vec::new();
        for w in 0..count(titles) {
            let (wt, wu) = (item(titles, w + 1), item(urls, w + 1));
            let current = match kind {
                Kind::Dia => {
                    let ids = item(tab_ids, w + 1);
                    let ids: Vec<Option<String>> = (0..count(ids)).map(|t| string(item(ids, t + 1))).collect();
                    by_id(string(item(active, w + 1)).as_deref(), &ids)
                }
                _ => from_one_based(msg_send![item(active, w + 1), int32Value]),
            };
            for t in 0..count(wt) {
                out.push(Tab {
                    window: w,
                    index: t,
                    title: string(item(wt, t + 1)).unwrap_or_default(),
                    url: string(item(wu, t + 1)).unwrap_or_default(),
                    active: current == Some(t),
                });
            }
        }
        Ok(out)
    }
}

/// Compiles and runs AppleScript source, returning the result descriptor.
fn run(source: &str) -> Result<*mut AnyObject, String> {
    unsafe {
        let text = NSString::from_str(source);
        let script: *mut AnyObject = msg_send![objc2::class!(NSAppleScript), alloc];
        let script: *mut AnyObject = msg_send![script, initWithSource: &*text];
        let mut error: *mut AnyObject = std::ptr::null_mut();
        let result: *mut AnyObject = msg_send![script, executeAndReturnError: &mut error];
        let _: *mut AnyObject = msg_send![script, autorelease];
        if result.is_null() {
            let message = if error.is_null() {
                "no result".to_string()
            } else {
                let desc: *mut AnyObject = msg_send![error, description];
                string_of(desc)
            };
            return Err(message);
        }
        Ok(result)
    }
}

// NSAppleEventDescriptor helpers. Lists are 1-based; a missing item is null.

unsafe fn count(list: *mut AnyObject) -> usize {
    if list.is_null() {
        return 0;
    }
    let n: isize = unsafe { msg_send![list, numberOfItems] };
    n.max(0) as usize
}

unsafe fn item(list: *mut AnyObject, i: usize) -> *mut AnyObject {
    if list.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { msg_send![list, descriptorAtIndex: i as isize] }
}

unsafe fn string(desc: *mut AnyObject) -> Option<String> {
    if desc.is_null() {
        return None;
    }
    let s: *mut AnyObject = unsafe { msg_send![desc, stringValue] };
    (!s.is_null()).then(|| string_of(s))
}

fn string_of(s: *mut AnyObject) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe {
        let utf8: *const std::ffi::c_char = msg_send![s, UTF8String];
        if utf8.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(window: usize, index: usize) -> Tab {
        Tab { window, index, title: String::new(), url: String::new(), active: false }
    }

    #[test]
    fn knows_browsers() {
        assert!(is_browser("com.apple.Safari"));
        assert!(is_browser("company.thebrowser.dia"));
        assert!(is_browser("com.google.Chrome"));
        assert!(!is_browser("com.apple.finder"));
        assert!(BROWSERS.iter().all(|b| is_browser(b)));
    }

    #[test]
    fn active_from_index() {
        assert_eq!(from_one_based(1), Some(0));
        assert_eq!(from_one_based(5), Some(4));
        assert_eq!(from_one_based(0), None);
    }

    #[test]
    fn active_from_id() {
        let ids = vec![Some("a".into()), None, Some("c".into())];
        assert_eq!(by_id(Some("c"), &ids), Some(2));
        assert_eq!(by_id(Some("z"), &ids), None);
        assert_eq!(by_id(None, &ids), None);
    }

    #[test]
    fn focus_scripts_are_one_based() {
        let s = focus_script("com.apple.Safari", &tab(0, 2)).unwrap();
        assert!(s.contains("set current tab of window 1 to tab 3 of window 1"));
        let c = focus_script("com.google.Chrome", &tab(1, 0)).unwrap();
        assert!(c.contains("set active tab index of window 2 to 1"));
        let d = focus_script("company.thebrowser.dia", &tab(0, 4)).unwrap();
        assert!(d.contains("focus tab 5 of window 1"));
        assert!(focus_script("com.apple.finder", &tab(0, 0)).is_none());
    }
}
