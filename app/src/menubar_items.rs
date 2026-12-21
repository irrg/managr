//! The items in the menu bar (macOS 27 and later), read and used through
//! Accessibility. Runs in a mod's helper app (broker.rs).
//!
//! On macOS 27 the menu bar is drawn by MenuBarAgent: it has one window per
//! menu bar (and per space), and each child of a window is a slot with the
//! item's frame. An app's slot holds the app's AXApplication element, and
//! under it an AXMenuBarItem with the subrole AXMenuExtra, which takes
//! AXPress and holds the item's menu. MenuBarAgent's own items (Wi-Fi, the
//! clock…) hold that menu extra in a view instead, with an identifier like
//! `com.apple.menuextra.wifi`, used here in place of a bundle id.
//! Adapted from Chest's MenuBarItems (MIT, see NOTICE).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use objc2::msg_send;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{CFRetained, CFString};
use rift_wm::sys::axuielement::AXUIElement;
use serde_json::{Value, json};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rect {
    origin: Point,
    size: Point,
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    fn AXUIElementSetMessagingTimeout(element: *const c_void, seconds: f32) -> i32;
    fn AXUIElementPerformAction(element: *const c_void, action: *const c_void) -> i32;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CGEventSourceCreate(state: i32) -> *mut c_void;
    fn CGEventCreateMouseEvent(source: *mut c_void, kind: u32, at: Point, button: u32) -> *mut c_void;
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGEventCreate(source: *mut c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> Point;
    fn CGWarpMouseCursorPosition(at: Point) -> i32;
    fn CFRelease(object: *const c_void);
    fn AXUIElementGetPid(element: *const c_void, pid: *mut i32) -> i32;
}

/// Whether this macOS draws the menu bar in MenuBarAgent (27 and later).
pub fn supported() -> bool {
    major_version() >= 27
}

fn major_version() -> u32 {
    let mut buf = [0u8; 32];
    let mut len = buf.len();
    let name = c"kern.osproductversion";
    let ok = unsafe { libc::sysctlbyname(name.as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
    if !ok {
        return 0;
    }
    let text = String::from_utf8_lossy(&buf[..len.saturating_sub(1)]).into_owned();
    text.split('.').next().and_then(|m| m.trim_matches('\0').parse().ok()).unwrap_or(0)
}

/// Whether this process has Accessibility (true before macOS 27, where
/// there's nothing to read).
pub fn trusted() -> bool {
    !supported() || unsafe { AXIsProcessTrusted() }
}

static PROMPTED: AtomicBool = AtomicBool::new(false);

/// Ok when this process has Accessibility. Otherwise macOS is asked once to
/// list it (its prompt), and the error names the app to allow.
fn check_access() -> Result<(), String> {
    if !supported() {
        return Err("menu bar items can be read on macOS 27 and later".into());
    }
    if unsafe { AXIsProcessTrusted() } {
        return Ok(());
    }
    // Asked once until a restart, not once per helper: each leaves when refused (broker.rs).
    let asked = std::env::temp_dir().join(format!("{}-asked-accessibility", own_name()));
    let first = !asked.exists();
    if first && !PROMPTED.swap(true, Ordering::SeqCst) {
        let _ = std::fs::write(&asked, b"");
        autoreleasepool(|_| unsafe {
            let key = objc2_foundation::NSString::from_str("AXTrustedCheckOptionPrompt");
            let yes: *mut AnyObject = msg_send![objc2::class!(NSNumber), numberWithBool: true];
            let options: *mut AnyObject = msg_send![objc2::class!(NSDictionary), dictionaryWithObject: yes, forKey: &*key];
            AXIsProcessTrustedWithOptions(options as *const c_void);
        });
    }
    // macOS 27.3 renamed the Accessibility list.
    Err(format!("Allow {} in Privacy & Security › System & App Protection Override (Accessibility on earlier macOS)", own_name()))
}

/// This app's name (the helper's, "Managr Menu Bar").
fn own_name() -> String {
    autoreleasepool(|_| unsafe {
        let bundle: *mut AnyObject = msg_send![objc2::class!(NSBundle), mainBundle];
        let key = objc2_foundation::NSString::from_str("CFBundleName");
        let name: *mut AnyObject = msg_send![bundle, objectForInfoDictionaryKey: &*key];
        ns_string(name).unwrap_or_else(|| "Managr".into())
    })
}

unsafe fn ns_string(s: *mut AnyObject) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let s = unsafe { &*(s as *const objc2_foundation::NSString) };
    Some(s.to_string())
}

/// (bundle id, name) of a running process.
fn app_of(pid: i32) -> Option<(String, String)> {
    autoreleasepool(|_| unsafe {
        let app: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        if app.is_null() {
            return None;
        }
        let bundle: *mut AnyObject = msg_send![app, bundleIdentifier];
        let name: *mut AnyObject = msg_send![app, localizedName];
        let bundle = ns_string(bundle)?;
        Some((bundle.clone(), ns_string(name).unwrap_or(bundle)))
    })
}

fn agent_pid() -> Option<i32> {
    autoreleasepool(|_| unsafe {
        let id = objc2_foundation::NSString::from_str("com.apple.MenuBarAgent");
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        if n == 0 {
            return None;
        }
        let app: *mut AnyObject = msg_send![apps, objectAtIndex: 0usize];
        let pid: i32 = msg_send![app, processIdentifier];
        Some(pid)
    })
}

fn timeout(e: &AXUIElement, seconds: f32) {
    unsafe { AXUIElementSetMessagingTimeout(e.raw_ptr().as_ptr() as *const c_void, seconds) };
}

fn press(e: &AXUIElement) -> bool {
    // Opening a menu keeps the call waiting until it closes: a short
    // timeout, and a timeout counts as done.
    timeout(e, 0.25);
    let action = CFString::from_str("AXPress");
    let status = unsafe { AXUIElementPerformAction(e.raw_ptr().as_ptr() as *const c_void, CFRetained::as_ptr(&action).as_ptr() as *const c_void) };
    // 0 success, -25204 cannot complete (the wait above ran out).
    status == 0 || status == -25204
}

fn string(e: &AXUIElement, name: &'static str) -> Option<String> {
    let v = e.attribute(name).ok().flatten()?;
    let s = v.downcast::<CFString>().ok()?.to_string();
    (!s.is_empty()).then_some(s)
}

/// An element's children, each with the read timeout set (a timeout
/// holds only for the element it's set on).
fn children(e: &AXUIElement) -> Vec<AXUIElement> {
    let list = e.children().unwrap_or_default();
    for c in &list {
        timeout(c, READ);
    }
    list
}

const READ: f32 = 1.0;

/// One item as read: what a mod sees, plus the element to press.
struct Found {
    bundle: String,
    app: String,
    ident: String,
    title: String,
    frame: Rect,
    extra: Option<AXUIElement>,
    /// Switched off in the menu bar (menubar_hide.rs), so not drawn.
    hidden: bool,
}

/// An app's item identifier, when it names the item: OneDrive's is its
/// status text ("OneDrive\nSyncing 3 files"), new with every status, so
/// one like that (its label, or with spaces or lines) isn't an identity.
fn identity(ident: Option<String>, title: &str) -> String {
    match ident {
        Some(i) if i != title && !i.chars().any(char::is_whitespace) => i,
        _ => String::new(),
    }
}

/// Items with no title of their own: SystemUIServer (the host of older
/// items) never shows as a name, and a second untitled item of an app
/// gets a number ("Itsyhome 2"), counted per app (SystemUIServer's items
/// per identifier), hidden ones included.
fn name_untitled(out: &mut [Found]) {
    let mut seen: std::collections::HashMap<(String, String), usize> = std::collections::HashMap::new();
    for f in out.iter_mut() {
        if f.app == "SystemUIServer" {
            // By its identifier, else its own label, else a plain name.
            let own = (f.title != "SystemUIServer").then(|| f.title.clone());
            f.app = if !f.ident.is_empty() { system_name(&f.ident) } else { own.clone().unwrap_or_else(|| "Menu bar item".into()) };
            if own.is_none() {
                f.title = f.app.clone();
            }
        }
        if f.title == f.app {
            let n = seen.entry((f.bundle.clone(), f.app.clone())).or_insert(0);
            *n += 1;
            if *n > 1 {
                f.title = format!("{} {}", f.app, n);
            }
        }
    }
}

/// An item's own label: its title, description or help text.
fn label(e: &AXUIElement) -> Option<String> {
    string(e, "AXTitle").or_else(|| string(e, "AXDescription")).or_else(|| string(e, "AXHelp"))
}

/// Which of a view's identifiers names the item: a menuextra one first,
/// else the first.
fn pick_ident<'a>(idents: impl Iterator<Item = &'a str> + Clone) -> Option<usize> {
    idents.clone().position(|i| i.starts_with("com.apple.menuextra.")).or_else(|| (idents.count() > 0).then_some(0))
}

/// The menu extra under an app's element: AXMenuExtra in its extras bar.
fn extra_of(owner: &AXUIElement) -> Option<AXUIElement> {
    for bar in children(owner) {
        for item in children(&bar) {
            if item.subrole().ok().as_deref() == Some("AXMenuExtra") {
                return Some(item);
            }
        }
    }
    None
}

/// The items in the main screen's menu bar, left to right.
fn read() -> Result<Vec<Found>, String> {
    check_access()?;
    let agent = agent_pid().ok_or("MenuBarAgent isn't running")?;
    let app = AXUIElement::application(agent);
    timeout(&app, READ);
    let main = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    let mut out: Vec<Found> = Vec::new();
    for window in app.windows().map_err(|e| format!("MenuBarAgent: {e}"))? {
        timeout(&window, READ);
        let Ok(w) = window.frame() else { continue };
        // The main screen's bar only (a dragged item's window rises above it).
        if !on_main_bar((w.origin.x, w.origin.y, w.size.width), (main.origin.x, main.size.x)) {
            continue;
        }
        for slot in children(&window) {
            let Ok(f) = slot.frame() else { continue };
            if f.size.width <= 0.0 {
                continue;
            }
            let frame = Rect { origin: Point { x: f.origin.x, y: f.origin.y }, size: Point { x: f.size.width, y: f.size.height } };
            let Some(owner) = children(&slot).into_iter().next() else { continue };
            let Ok(pid) = owner.process_id() else { continue };
            let found = if pid == agent {
                // MenuBarAgent's own item: the extra is under a hosting view.
                // The menuextra identifier first, so the id stays the same
                // from read to read when a view holds others too.
                let kids: Vec<_> = children(&owner).into_iter().filter_map(|c| string(&c, "AXIdentifier").map(|i| (i, c))).collect();
                let Some(at) = pick_ident(kids.iter().map(|(i, _)| i.as_str())) else { continue };
                let (ident, extra) = kids.into_iter().nth(at).expect("picked");
                let title = string(&extra, "AXDescription").or_else(|| string(&extra, "AXTitle")).unwrap_or_else(|| system_name(&ident));
                let pressable = extra_of(&owner).or(Some(extra));
                Found { bundle: ident.clone(), app: system_name(&ident), ident: String::new(), title, frame, extra: pressable, hidden: false }
            } else {
                let Some((bundle, name)) = app_of(pid) else { continue };
                // No menu extra under it: not a menu bar item (a process's
                // stand-in slot), so not listed.
                let Some(extra) = extra_of(&owner) else { continue };
                let title = label(&extra).unwrap_or_else(|| name.clone());
                let ident = identity(string(&extra, "AXIdentifier"), &title);
                Found { bundle, app: name, ident, title, frame, extra: Some(extra), hidden: false }
            };
            // The same item shows in every space's window, and sometimes
            // twice in one (stand-ins): keep one. Apple's items are one
            // each, wherever drawn: a stand-in elsewhere would make a
            // second id that comes and goes.
            let apple = pid == agent;
            let same = |o: &Found| o.bundle == found.bundle && o.ident == found.ident && (apple || (o.frame.origin.x - found.frame.origin.x).abs() < 2.0);
            if !out.iter().any(same) {
                out.push(found);
            }
        }
    }
    out.sort_by(|a, b| a.frame.origin.x.total_cmp(&b.frame.origin.x));
    // Apps switched off in the menu bar: their items aren't drawn, but the
    // app's extras menu bar still holds them (measured by Chest), after
    // the drawn ones.
    for bundle in crate::menubar_hide::hidden_bundles() {
        if out.iter().any(|f| f.bundle == bundle) {
            continue;
        }
        for (pid, name) in pids_of(&bundle) {
            let app = AXUIElement::application(pid);
            timeout(&app, READ);
            let Some(extra) = extra_of(&app) else { continue };
            let title = label(&extra).unwrap_or_else(|| name.clone());
            let ident = identity(string(&extra, "AXIdentifier"), &title);
            // One per item: helper processes of the same bundle (several
            // copies of an app's helper) list it once.
            if out.iter().any(|f| f.hidden && f.bundle == bundle && f.ident == ident) {
                continue;
            }
            out.push(Found { bundle: bundle.clone(), app: name, ident, title, frame: Rect::default(), extra: Some(extra), hidden: true });
        }
    }
    name_untitled(&mut out);
    Ok(out)
}

/// The bundles of the items drawn in the menu bar now, for menubar_hide's
/// log. Empty without Accessibility (never asks for it).
pub fn drawn_bundles() -> Vec<String> {
    if !supported() || !unsafe { AXIsProcessTrusted() } {
        return Vec::new();
    }
    let mut out: Vec<String> = read().unwrap_or_default().into_iter().filter(|f| !f.hidden).map(|f| f.bundle).collect();
    out.sort();
    out.dedup();
    out
}

/// Running processes with a bundle id: (pid, name).
fn pids_of(bundle: &str) -> Vec<(i32, String)> {
    autoreleasepool(|_| unsafe {
        let id = objc2_foundation::NSString::from_str(bundle);
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        (0..n)
            .map(|i| {
                let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
                let pid: i32 = msg_send![app, processIdentifier];
                let name: *mut AnyObject = msg_send![app, localizedName];
                (pid, ns_string(name).unwrap_or_else(|| bundle.to_string()))
            })
            .collect()
    })
}

/// Clicks the first drawn item of a bundle (or menu extra id); false
/// while it isn't drawn.
pub fn click_bundle(bundle: &str) -> bool {
    let Ok(list) = read() else { return false };
    let Some(f) = list.into_iter().find(|f| f.bundle == bundle && !f.hidden) else { return false };
    let r = f.frame;
    r.size.x > 0.0 && click(Point { x: r.origin.x + r.size.x / 2.0, y: r.origin.y + r.size.y / 2.0 })
}

/// The bundle part of an item id ("bundle|identifier|n").
fn bundle_of_id(id: &str) -> &str {
    id.split('|').next().unwrap_or_default()
}

/// A readable name for MenuBarAgent's own items: `com.apple.menuextra.wifi` → "wifi".
fn system_name(ident: &str) -> String {
    ident.strip_prefix("com.apple.menuextra.").unwrap_or(ident).to_string()
}

/// Ids for items in order: bundle, identifier, and which of that pair it is
/// left to right, so ids stay put while titles change (a clock).
fn ids(keys: &[(String, String)]) -> Vec<String> {
    let mut seen: Vec<&(String, String)> = Vec::new();
    keys.iter()
        .map(|k| {
            let n = seen.iter().filter(|s| **s == k).count();
            seen.push(k);
            format!("{}|{}|{}", k.0, k.1, n)
        })
        .collect()
}

fn with_ids() -> Result<Vec<(String, Found)>, String> {
    let list = read()?;
    let keys: Vec<(String, String)> = list.iter().map(|f| (f.bundle.clone(), f.ident.clone())).collect();
    Ok(ids(&keys).into_iter().zip(list).collect())
}

fn find(id: &str) -> Result<Found, String> {
    with_ids()?.into_iter().find(|(i, _)| i == id).map(|(_, f)| f).ok_or_else(|| "that menu bar item is gone".to_string())
}

/// The items, as `menuBarItems()` gives them. Empty before macOS 27.
pub fn items() -> Result<Value, String> {
    if !supported() {
        return Ok(json!([]));
    }
    Ok(Value::Array(
        with_ids()?
            .into_iter()
            .map(|(id, f)| {
                json!({
                    "id": id, "app": f.app, "bundle": f.bundle, "title": f.title,
                    "frame": { "x": f.frame.origin.x, "y": f.frame.origin.y, "width": f.frame.size.x, "height": f.frame.size.y },
                    "hidden": f.hidden,
                })
            })
            .collect(),
    ))
}

/// Whether AXPress is the way to open an item: only for an app's item
/// with a menu read over AX. Apple's items take AXPress and do nothing,
/// and SwiftUI MenuBarExtra items can stay highlighted after one.
fn press_works(f: &Found) -> bool {
    let apple = f.bundle.starts_with("com.apple.") || f.bundle.starts_with(':');
    !apple && f.extra.as_ref().and_then(menu_of).is_some()
}

/// Presses an item: AXPress where that works, else a click in the middle
/// of its frame.
pub fn press_item(id: &str) -> Result<Value, String> {
    let f = match find(id) {
        Ok(f) => f,
        // One of Apple's items, switched off: shown for a moment.
        Err(_) if crate::menubar_hide::system_hidden(bundle_of_id(id)) => return Ok(json!(crate::menubar_hide::peek(bundle_of_id(id)))),
        Err(e) => return Err(e),
    };
    // Switched off: pressed where it was last drawn (it has no frame now).
    if f.hidden {
        return Ok(json!(f.extra.as_ref().is_some_and(press)));
    }
    if press_works(&f) && f.extra.as_ref().is_some_and(press) {
        return Ok(json!(true));
    }
    // Click only an item shown whole on the main screen, else whatever
    // sits there would get the click.
    let main = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    let r = f.frame;
    let inside = r.size.x > 0.0
        && r.size.y > 0.0
        && r.origin.x >= main.origin.x
        && r.origin.y >= main.origin.y
        && r.origin.x + r.size.x <= main.origin.x + main.size.x
        && r.origin.y + r.size.y <= main.origin.y + main.size.y;
    if !inside {
        eprintln!("menubar: not clicking {id}: its frame {r:?} isn't on the main screen");
        return Ok(json!(false));
    }
    let at = Point { x: r.origin.x + r.size.x / 2.0, y: r.origin.y + r.size.y / 2.0 };
    Ok(json!(click(at)))
}

/// Until when (ms since 1970) Managr is clicking a menu bar item for a
/// mod: surfaces over the menu bar (the Menu Bar mod's bar) let clicks
/// through meanwhile (`pointer().synthetic`), or the click lands on them.
static CLICKING_UNTIL: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Whether this process is clicking a menu bar item now (see `CLICKING_UNTIL`).
pub fn clicking() -> bool {
    now_ms() < CLICKING_UNTIL.load(Ordering::SeqCst)
}

/// How long a surface has to hear of a click before it's sent: a couple
/// of the bar's 33 ms polls.
const CLICK_NOTICE: u64 = 80;

/// A left click at a point, from the HID state (MenuBarAgent ignores
/// clicks from other sources). The pointer goes back where it was. Said
/// beforehand (`clicking()`), so a surface over the item lets it through.
fn click(at: Point) -> bool {
    CLICKING_UNTIL.store(now_ms() + CLICK_NOTICE + 400, Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(CLICK_NOTICE));
    unsafe {
        let here = CGEventCreate(std::ptr::null_mut());
        let back = (!here.is_null()).then(|| CGEventGetLocation(here));
        if !here.is_null() {
            CFRelease(here);
        }
        let source = CGEventSourceCreate(1);
        let mut done = true;
        // Moved, down, up.
        for kind in [5u32, 1, 2] {
            let e = CGEventCreateMouseEvent(source, kind, at, 0);
            if e.is_null() {
                done = false;
                continue;
            }
            // kCGMouseEventClickState
            if kind != 5 {
                CGEventSetIntegerValueField(e, 1, 1);
            }
            CGEventPost(0, e);
            CFRelease(e);
        }
        if let Some(back) = back {
            CGWarpMouseCursorPosition(back);
        }
        if !source.is_null() {
            CFRelease(source);
        }
        done
    }
}

/// The front app's pid, from Accessibility (the app whose menus show).
fn front_pid() -> Option<i32> {
    let sys = AXUIElement::system_wide();
    timeout(&sys, READ);
    let app = sys.attribute("AXFocusedApplication").ok().flatten()?;
    let mut pid = 0;
    let ok = unsafe { AXUIElementGetPid(CFRetained::as_ptr(&app).as_ptr() as *const c_void, &mut pid) } == 0;
    (ok && pid > 0).then_some(pid)
}

/// The front app's menus in the main screen's menu bar (Apple, its name,
/// File, Edit…): the frame around them, in points from the main screen's
/// top left, and the app's bundle id; null when it has none there.
pub fn app_menus() -> Result<Value, String> {
    if !supported() {
        return Ok(Value::Null);
    }
    check_access()?;
    let Some(pid) = front_pid() else { return Ok(Value::Null) };
    let app = AXUIElement::application(pid);
    timeout(&app, READ);
    let Some(bar) = children(&app).into_iter().find(|c| c.role().ok().as_deref() == Some("AXMenuBar")) else { return Ok(Value::Null) };
    let main = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    let frames: Vec<(f64, f64, f64, f64)> = children(&bar)
        .iter()
        .filter_map(|m| m.frame().ok())
        .map(|f| (f.origin.x, f.origin.y, f.size.width, f.size.height))
        .collect();
    let Some((x, y, w, h)) = menus_extent(&frames, (main.origin.x, main.origin.y, main.size.x)) else { return Ok(Value::Null) };
    let bundle = app_of(pid).map(|(b, _)| b);
    Ok(json!({ "x": x, "y": y, "width": w, "height": h, "bundle": bundle }))
}

/// Everything drawn in the main screen's menu bar's items (every slot,
/// listed or not: Managr's own item, the System & App Protection Override
/// indicator, items without a menu extra): `{ x, width }` from the
/// leftmost's left edge to the rightmost's right end, in points from the
/// main screen's top left; null when nothing is drawn.
pub fn drawn() -> Result<Value, String> {
    if !supported() {
        return Ok(Value::Null);
    }
    check_access()?;
    let agent = agent_pid().ok_or("MenuBarAgent isn't running")?;
    let app = AXUIElement::application(agent);
    timeout(&app, READ);
    let main = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    let mut slots: Vec<(f64, f64)> = Vec::new();
    for window in app.windows().map_err(|e| format!("MenuBarAgent: {e}"))? {
        timeout(&window, READ);
        let Ok(w) = window.frame() else { continue };
        if !on_main_bar((w.origin.x, w.origin.y, w.size.width), (main.origin.x, main.size.x)) {
            continue;
        }
        slots.extend(children(&window).iter().filter_map(|s| s.frame().ok()).map(|f| (f.origin.x, f.size.width)));
    }
    Ok(span_of(&slots).map_or(Value::Null, |(x, w)| json!({ "x": x, "width": w })))
}

/// Whether a MenuBarAgent window at (x, y, width) is the main screen's bar
/// (at `main`'s x, `main` wide): a dragged item's window rises above it.
fn on_main_bar(w: (f64, f64, f64), main: (f64, f64)) -> bool {
    w.1.abs() <= 2.0 && w.0 >= main.0 - 1.0 && w.0 + w.2 <= main.0 + main.1 + 1.0
}

/// The span (x, width) of slots at (x, width), skipping empty ones; None
/// without any.
fn span_of(slots: &[(f64, f64)]) -> Option<(f64, f64)> {
    let drawn = slots.iter().filter(|(_, w)| *w > 0.0);
    let left = drawn.clone().map(|(x, _)| *x).reduce(f64::min)?;
    let right = drawn.map(|(x, w)| x + w).reduce(f64::max)?;
    Some((left, right - left))
}

/// The frame around menus (x, y, width, height) on the screen at
/// (x, y, width), skipping empty ones and any elsewhere; None without any.
fn menus_extent(frames: &[(f64, f64, f64, f64)], screen: (f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let (sx, sy, sw) = screen;
    let on: Vec<_> = frames.iter().filter(|f| f.2 > 0.0 && f.3 > 0.0 && f.0 >= sx - 1.0 && f.0 + f.2 <= sx + sw + 1.0 && (f.1 - sy).abs() <= 2.0).collect();
    let left = on.iter().map(|f| f.0).reduce(f64::min)?;
    let right = on.iter().map(|f| f.0 + f.2).reduce(f64::max)?;
    let height = on.iter().map(|f| f.3).reduce(f64::max)?;
    Some((left, sy, right - left, height))
}

/// The menu under an item's extra, if it has one.
fn menu_of(extra: &AXUIElement) -> Option<AXUIElement> {
    timeout(extra, READ);
    children(extra).into_iter().find(|c| c.role().ok().as_deref() == Some("AXMenu"))
}

/// The menu items of a menu (separators included, so indexes match).
fn entries_of(menu: &AXUIElement) -> Vec<AXUIElement> {
    children(menu).into_iter().filter(|c| c.role().ok().as_deref() == Some("AXMenuItem")).collect()
}

fn describe(menu: &AXUIElement, depth: usize) -> Value {
    Value::Array(
        entries_of(menu)
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let title = string(item, "AXTitle").unwrap_or_default();
                let enabled = item.bool_attribute("AXEnabled").unwrap_or(true);
                let checked = string(item, "AXMenuItemMarkChar").is_some();
                let mut v = json!({ "title": title, "enabled": enabled, "checked": checked, "index": index });
                if depth < 4
                    && let Some(sub) = children(item).into_iter().find(|c| c.role().ok().as_deref() == Some("AXMenu"))
                {
                    v["children"] = describe(&sub, depth + 1);
                }
                v
            })
            .collect(),
    )
}

/// An item's menu entries; null when it has no menu (a popover, a window).
/// Reading it makes the app update the menu, as opening it would.
pub fn item_menu(id: &str) -> Result<Value, String> {
    let f = match find(id) {
        Ok(f) => f,
        // Apple's switched-off items: no menu to read; pressing peeks.
        Err(_) if crate::menubar_hide::system_hidden(bundle_of_id(id)) => return Ok(Value::Null),
        Err(e) => return Err(e),
    };
    Ok(f.extra.as_ref().and_then(menu_of).map(|m| describe(&m, 0)).unwrap_or(Value::Null))
}

/// Runs the entry at `path` (indexes down through submenus) without the
/// menu showing.
pub fn run_entry(id: &str, path: &[usize]) -> Result<Value, String> {
    let f = find(id)?;
    let Some(mut menu) = f.extra.as_ref().and_then(menu_of) else { return Ok(json!(false)) };
    for (depth, &i) in path.iter().enumerate() {
        let Some(item) = entries_of(&menu).into_iter().nth(i) else { return Ok(json!(false)) };
        if depth + 1 == path.len() {
            return Ok(json!(press(&item)));
        }
        let Some(sub) = children(&item).into_iter().find(|c| c.role().ok().as_deref() == Some("AXMenu")) else { return Ok(json!(false)) };
        menu = sub;
    }
    Ok(json!(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_spans_every_slot() {
        // Measured on macOS 27.3: the protection indicator and Managr's
        // item have no menu extra (not listed), left of Control Center.
        let slots = [(1548.5, 26.0), (1590.5, 117.5), (1471.5, 35.0), (1506.5, 34.0), (1400.0, 0.0)];
        assert_eq!(span_of(&slots), Some((1471.5, 1708.0 - 1471.5)));
        assert_eq!(span_of(&[(10.0, 0.0)]), None);
        assert!(on_main_bar((0.0, 0.0, 1728.0), (0.0, 1728.0)));
        assert!(!on_main_bar((0.0, 30.0, 1728.0), (0.0, 1728.0)));
    }

    #[test]
    fn ids_count_repeats() {
        let k = |a: &str, b: &str| (a.to_string(), b.to_string());
        let got = ids(&[k("a", ""), k("b", "x"), k("a", ""), k("b", "y")]);
        assert_eq!(got, ["a||0", "b|x|0", "a||1", "b|y|0"]);
    }

    #[test]
    fn untitled_items_are_numbered_per_app() {
        let f = |bundle: &str, app: &str, ident: &str, title: &str, hidden: bool| Found {
            bundle: bundle.into(),
            app: app.into(),
            ident: ident.into(),
            title: title.into(),
            frame: Rect::default(),
            extra: None,
            hidden,
        };
        let mut list = vec![
            f("com.apple.systemuiserver", "SystemUIServer", "com.apple.menuextra.a", "SystemUIServer", false),
            f("com.apple.systemuiserver", "SystemUIServer", "com.apple.menuextra.b", "SystemUIServer", false),
            f("com.apple.systemuiserver", "SystemUIServer", "", "Text Input", false),
            f("com.apple.systemuiserver", "SystemUIServer", "", "SystemUIServer", false),
            f("com.itsy", "Itsyhome", "", "Itsyhome", false),
            f("com.itsy", "Itsyhome", "", "Itsyhome", true),
        ];
        name_untitled(&mut list);
        let titles: Vec<_> = list.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["a", "b", "Text Input", "Menu bar item", "Itsyhome", "Itsyhome 2"]);
        assert_eq!(list[2].app, "Text Input");
    }

    #[test]
    fn an_identifier_that_is_the_status_text_is_no_identity() {
        let od = "OneDrive\nSyncing 3 files";
        assert_eq!(identity(Some(od.into()), od), "");
        assert_eq!(identity(Some(od.into()), "OneDrive"), "");
        assert_eq!(identity(Some("Status Item".into()), "Other"), "");
        assert_eq!(identity(Some("com.x.status".into()), "X"), "com.x.status");
        assert_eq!(identity(None, "X"), "");
        // Every status, one id.
        let k = |t: &str| ("com.microsoft.OneDrive-mac".to_string(), identity(Some(t.into()), t));
        assert_eq!(ids(&[k("OneDrive\nSyncing")]), ids(&[k("OneDrive\nBacked up and synced")]));
    }

    #[test]
    fn menuextra_identifier_first() {
        assert_eq!(pick_ident(["x.view", "com.apple.menuextra.siri"].into_iter()), Some(1));
        assert_eq!(pick_ident(["x.view", "y"].into_iter()), Some(0));
        assert_eq!(pick_ident(std::iter::empty::<&str>()), None);
    }

    #[test]
    fn system_names() {
        assert_eq!(system_name("com.apple.menuextra.wifi"), "wifi");
        assert_eq!(system_name(":com.apple.clock:x"), ":com.apple.clock:x");
    }

    #[test]
    fn app_menus_span_the_ones_on_the_screen() {
        let screen = (0.0, 0.0, 1728.0);
        let got = menus_extent(&[(10.0, 0.0, 30.0, 33.0), (40.0, 0.0, 60.0, 33.0), (0.0, 0.0, 0.0, 0.0), (2000.0, 0.0, 40.0, 24.0)], screen);
        assert_eq!(got, Some((10.0, 0.0, 90.0, 33.0)));
        assert_eq!(menus_extent(&[], screen), None);
        // Off the menu bar (a torn-off menu, say): not counted.
        assert_eq!(menus_extent(&[(10.0, 300.0, 30.0, 20.0)], screen), None);
    }

    #[test]
    fn not_clicking_until_a_click() {
        assert!(!clicking());
    }

    #[test]
    fn reads_the_version() {
        assert!(major_version() >= 11);
    }
}
