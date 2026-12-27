//! Keeps the rail above everything, on every desktop, through app switches.

use objc2::msg_send;
use objc2::runtime::AnyObject;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

// NSWindowCollectionBehavior bits.
const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
const STATIONARY: usize = 1 << 4; // not moved by Exposé / Mission Control
const IGNORES_CYCLE: usize = 1 << 6; // not in Cmd-` window cycling
const FULL_SCREEN_AUXILIARY: usize = 1 << 8; // allowed over full-screen apps
// Above the menu bar's level (24) and other apps' floating panels.
const STATUS_WINDOW_LEVEL: isize = 25;

pub fn always_on_top(window: &gpui::Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
    unsafe {
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        // GPUI makes even title-bar-less windows "titled", and macOS rounds
        // titled windows. Borderless windows are square. Set first: changing
        // the style mask resets some window properties set below.
        const NONACTIVATING_PANEL: usize = 1 << 7;
        let _: () = msg_send![ns_window, setStyleMask: NONACTIVATING_PANEL];
        // Panels hide when their app stops being frontmost; the rail never should.
        let _: () = msg_send![ns_window, setHidesOnDeactivate: false];
        // No zoom and fade as it opens or closes (GPUI gives pop-ups the
        // utility window's): moving fast along the rail, the popover left
        // behind would shrink away over the next one.
        const ANIMATION_NONE: isize = 2;
        let _: () = msg_send![ns_window, setAnimationBehavior: ANIMATION_NONE];
        // The window is wider than the drawn rail: macOS's shadow and its 1px
        // outline would trace the invisible part.
        let _: () = msg_send![ns_window, setHasShadow: false];
        let _: () = msg_send![ns_window, setOpaque: false];
        let clear: *mut AnyObject = msg_send![objc2::class!(NSColor), clearColor];
        let _: () = msg_send![ns_window, setBackgroundColor: clear];
        let _: () = msg_send![ns_window, setLevel: STATUS_WINDOW_LEVEL];
        let _: () = msg_send![
            ns_window,
            setCollectionBehavior: CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE | FULL_SCREEN_AUXILIARY
        ];
    }
}

/// The level of Managr's own windows that ask for approval (MAN-41,
/// decision 0046): one above every surface (STATUS_WINDOW_LEVEL), so no
/// surface or tile of a mod you add sits over them. Mods have no way to
/// set a window's level.
pub const APPROVAL_WINDOW_LEVEL: isize = STATUS_WINDOW_LEVEL + 1;
const NORMAL_WINDOW_LEVEL: isize = 0;

/// A surface that asks for approval (setup's card): above every other
/// surface, and key, so its buttons can arm (managr/ui's `guarded`).
pub fn approval_on_top(window: &gpui::Window) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        let _: () = msg_send![w, setLevel: APPROVAL_WINDOW_LEVEL];
        let _: () = msg_send![w, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
    }
}

/// A tile that asks for approval (Preferences): above everything while it's
/// the key window, an ordinary window again once it isn't (it shouldn't
/// float over your other apps). Not key, its guarded buttons are off.
pub fn set_approval_level(window: &gpui::Window, key: bool) {
    let Some(w) = ns_window(window) else { return };
    let level = if key { APPROVAL_WINDOW_LEVEL } else { NORMAL_WINDOW_LEVEL };
    unsafe {
        let _: () = msg_send![w, setLevel: level];
    }
}

/// Whether a window is clear to act in (MAN-41): on screen, not hidden by
/// anything (occlusion), the key window, and with no on-screen window of
/// any app (Managr's own included) above it that overlaps it. What another
/// window is called isn't read (no Screen Recording): only its frame,
/// alpha and place in the order.
pub fn window_clear(window: &gpui::Window) -> bool {
    let Some(w) = ns_window(window) else { return false };
    const OCCLUSION_VISIBLE: usize = 1 << 1;
    let (key, visible, occlusion, number): (bool, bool, usize, isize) =
        unsafe { (msg_send![w, isKeyWindow], msg_send![w, isVisible], msg_send![w, occlusionState], msg_send![w, windowNumber]) };
    if !key || !visible || occlusion & OCCLUSION_VISIBLE == 0 {
        return false;
    }
    let Ok(number) = u32::try_from(number) else { return false };
    let Some(own) = window_frames(INCLUDING_WINDOW, number).into_iter().find(|f| f.number == number) else { return false };
    !window_frames(ON_SCREEN_ABOVE | EXCLUDE_DESKTOP, number).iter().any(|f| f.number != number && f.alpha > 0. && overlaps(f.frame, own.frame))
}

/// The app whose window is over `window` (the nearest above it that
/// overlaps it, on screen and not clear), by the name the window server
/// gives its owner. Only names of apps, never of windows: no Screen
/// Recording. None when nothing covers it.
pub fn window_covered_by(window: &gpui::Window) -> Option<String> {
    let w = ns_window(window)?;
    let number: isize = unsafe { msg_send![w, windowNumber] };
    let number = u32::try_from(number).ok()?;
    let own = window_frames(INCLUDING_WINDOW, number).into_iter().find(|f| f.number == number)?;
    // Listed front to back: the last one over this window is nearest it;
    // the first is in front of everything, the one you'd move.
    window_frames(ON_SCREEN_ABOVE | EXCLUDE_DESKTOP, number)
        .into_iter()
        .find(|f| f.number != number && f.alpha > 0. && overlaps(f.frame, own.frame))
        .map(|f| f.owner.unwrap_or_else(|| "another app".into()))
}

const ON_SCREEN_ABOVE: u32 = 2;
const INCLUDING_WINDOW: u32 = 8;
const EXCLUDE_DESKTOP: u32 = 16;

/// A window as the window server lists it: its number, frame (top-left
/// origin, points) and alpha.
struct WindowFrame {
    number: u32,
    frame: (f64, f64, f64, f64),
    alpha: f64,
    /// Its app's name (kCGWindowOwnerName, given without Screen Recording).
    owner: Option<String>,
}

fn window_frames(option: u32, relative_to: u32) -> Vec<WindowFrame> {
    let mut out = Vec::new();
    unsafe {
        let list = CGWindowListCopyWindowInfo(option, relative_to);
        if list.is_null() {
            return out;
        }
        let key = |k: &str| objc2_foundation::NSString::from_str(k);
        let (k_num, k_alpha, k_bounds, k_owner) = (key("kCGWindowNumber"), key("kCGWindowAlpha"), key("kCGWindowBounds"), key("kCGWindowOwnerName"));
        let (k_x, k_y, k_w, k_h) = (key("X"), key("Y"), key("Width"), key("Height"));
        let n: usize = msg_send![list, count];
        for i in 0..n {
            let d: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let num = |dict: *mut AnyObject, k: &objc2_foundation::NSString| -> Option<f64> {
                let v: *mut AnyObject = msg_send![dict, objectForKey: k];
                if v.is_null() { None } else { Some(msg_send![v, doubleValue]) }
            };
            let bounds: *mut AnyObject = msg_send![d, objectForKey: &*k_bounds];
            let (Some(number), false) = (num(d, &k_num), bounds.is_null()) else { continue };
            let frame = (num(bounds, &k_x).unwrap_or(0.), num(bounds, &k_y).unwrap_or(0.), num(bounds, &k_w).unwrap_or(0.), num(bounds, &k_h).unwrap_or(0.));
            let owner: *mut AnyObject = msg_send![d, objectForKey: &*k_owner];
            let owner = (!owner.is_null()).then(|| (*(owner as *const objc2_foundation::NSString)).to_string()).filter(|n| !n.is_empty());
            out.push(WindowFrame { number: number as u32, frame, alpha: num(d, &k_alpha).unwrap_or(1.), owner });
        }
        let _: () = msg_send![list, release];
    }
    out
}

/// Whether two frames (x, y, width, height) share any area.
fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

fn ns_window(window: &gpui::Window) -> Option<*mut AnyObject> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return None };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    let w: *mut AnyObject = unsafe { msg_send![view, window] };
    (!w.is_null()).then_some(w)
}

/// While true, clicks pass through the whole window to what is underneath.
pub fn set_click_through(window: &gpui::Window, through: bool) {
    if let Some(w) = ns_window(window) {
        let _: () = unsafe { msg_send![w, setIgnoresMouseEvents: through] };
    }
}

/// Managr's bundle id (the rail's, and every tile's).
pub const MANAGR: &str = "dev.irrg.managr";

/// Whether a bundle id a mod passes is Managr's own (any case): what only
/// Managr's own mods may quit or hide (MAN-39).
pub fn is_managr(bundle: &str) -> bool {
    bundle.trim().eq_ignore_ascii_case(MANAGR)
}

/// A running app for mods (`apps()`): what's in the Dock now.
pub struct RunningApp {
    pub name: String,
    pub bundle: String,
    pub active: bool,
    pub hidden: bool,
}

/// Running apps that show in the Dock, in launch order, with which is in
/// front and which are hidden. Managr itself is left out.
pub fn running() -> Vec<RunningApp> {
    let front = frontmost_bundle();
    let mut out = Vec::new();
    unsafe {
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let apps: *mut AnyObject = msg_send![ws, runningApplications];
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let policy: isize = msg_send![app, activationPolicy];
            if policy != 0 {
                continue;
            }
            let name: *mut AnyObject = msg_send![app, localizedName];
            let bundle: *mut AnyObject = msg_send![app, bundleIdentifier];
            let (Some(name), Some(bundle)) = (ns_text(name), ns_text(bundle)) else { continue };
            if bundle == MANAGR {
                continue;
            }
            let hidden: bool = msg_send![app, isHidden];
            out.push(RunningApp { active: front.as_deref() == Some(bundle.as_str()), name, bundle, hidden });
        }
    }
    out
}

fn ns_text(s: *mut AnyObject) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let utf8: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    (!utf8.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned())
}

pub enum AppCommand {
    Hide,
    Quit,
}

/// Hides or quits every running instance of an app.
pub fn app_command(bundle: &str, command: AppCommand) {
    unsafe {
        let id = objc2_foundation::NSString::from_str(bundle);
        let apps: *mut AnyObject =
            msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            // Never Managr itself (this process, or an app whose id is
            // Managr's), however the id was spelled: quitting or hiding it
            // is for its own code, not a mod's command (MAN-39).
            let pid: i32 = msg_send![app, processIdentifier];
            let found: *mut AnyObject = msg_send![app, bundleIdentifier];
            let found = if found.is_null() { String::new() } else { (*(found as *const objc2_foundation::NSString)).to_string() };
            if pid as u32 == std::process::id() || is_managr(&found) {
                continue;
            }
            let done: bool = match command {
                AppCommand::Hide => msg_send![app, hide],
                AppCommand::Quit => msg_send![app, terminate],
            };
            if !done {
                eprintln!("managr: macOS refused to {} {bundle}", if matches!(command, AppCommand::Hide) { "hide" } else { "quit" });
            }
        }
    }
}

/// Where an app is installed.
pub fn app_path(bundle: &str) -> Option<String> {
    unsafe {
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let id = objc2_foundation::NSString::from_str(bundle);
        let url: *mut AnyObject = msg_send![ws, URLForApplicationWithBundleIdentifier: &*id];
        if url.is_null() {
            return None;
        }
        let path: *mut AnyObject = msg_send![url, path];
        if path.is_null() {
            return None;
        }
        let utf8: *const std::ffi::c_char = msg_send![path, UTF8String];
        (!utf8.is_null()).then(|| std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())
    }
}

/// A macOS helper that runs as an app but doesn't belong in a dock (like the
/// "allow Accessibility" warning): anything from /System/Library except
/// Finder. Real apps live in /Applications, /System/Applications or a home
/// folder.
pub fn is_system_helper(bundle: &str) -> bool {
    bundle != "com.apple.finder" && app_path(bundle).is_some_and(|p| is_helper_path(&p))
}

fn is_helper_path(path: &str) -> bool {
    path.starts_with("/System/Library/")
}

#[cfg(test)]
mod tests {
    use super::is_helper_path;

    #[test]
    fn helpers_are_the_system_library_ones() {
        assert!(is_helper_path("/System/Library/CoreServices/universalAccessAuthWarn.app"));
        assert!(!is_helper_path("/System/Applications/Music.app"));
        assert!(!is_helper_path("/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app"));
        assert!(!is_helper_path("/Applications/Dia.app"));
    }
}

/// The bundle id of the app in front.
pub fn frontmost_bundle() -> Option<String> {
    unsafe {
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let app: *mut AnyObject = msg_send![ws, frontmostApplication];
        if app.is_null() {
            return None;
        }
        let id: *mut AnyObject = msg_send![app, bundleIdentifier];
        if id.is_null() {
            return None;
        }
        let utf8: *const std::ffi::c_char = msg_send![id, UTF8String];
        (!utf8.is_null()).then(|| std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())
    }
}

/// An AppKit window, to act on later from outside GPUI's update (see
/// [`resend_view_size_in`]). Main thread only.
#[derive(Clone, Copy)]
pub struct NativeWindow(*mut AnyObject);

pub fn native(window: &gpui::Window) -> Option<NativeWindow> {
    ns_window(window).map(NativeWindow)
}

/// A screen for mods (`screens()`), in points from the main screen's top
/// left, as GPUI and mods measure: the whole screen, the part the menu bar
/// and Dock leave, and whether it's the main screen.
pub struct ScreenInfo {
    pub frame: (f64, f64, f64, f64),
    pub visible: (f64, f64, f64, f64),
    pub main: bool,
}

/// The main screen's height, to turn AppKit's bottom-up y around.
fn main_height() -> f64 {
    unsafe {
        let all: *mut AnyObject = msg_send![objc2::class!(NSScreen), screens];
        let count: usize = msg_send![all, count];
        if count == 0 {
            return 0.;
        }
        let first: *mut AnyObject = msg_send![all, objectAtIndex: 0usize];
        let f: objc2_foundation::NSRect = msg_send![first, frame];
        f.size.height
    }
}

fn top_down(r: objc2_foundation::NSRect, h: f64) -> (f64, f64, f64, f64) {
    (r.origin.x, h - (r.origin.y + r.size.height), r.size.width, r.size.height)
}

pub fn screens() -> Vec<ScreenInfo> {
    let h = main_height();
    let mut out = Vec::new();
    unsafe {
        let all: *mut AnyObject = msg_send![objc2::class!(NSScreen), screens];
        let count: usize = msg_send![all, count];
        for i in 0..count {
            let screen: *mut AnyObject = msg_send![all, objectAtIndex: i];
            let f: objc2_foundation::NSRect = msg_send![screen, frame];
            let v: objc2_foundation::NSRect = msg_send![screen, visibleFrame];
            out.push(ScreenInfo { frame: top_down(f, h), visible: top_down(v, h), main: i == 0 });
        }
    }
    out
}

/// The pointer, in points from the main screen's top left, and the mouse
/// buttons held down anywhere (bit 0 left, bit 1 right).
pub fn pointer() -> (f64, f64, usize) {
    let p: objc2_foundation::NSPoint = unsafe { msg_send![objc2::class!(NSEvent), mouseLocation] };
    let buttons: usize = unsafe { msg_send![objc2::class!(NSEvent), pressedMouseButtons] };
    (p.x, main_height() - p.y, buttons)
}

/// Moves and sizes a window, given in points from the main screen's top
/// left. Call it from outside GPUI's update (a spawned task), so GPUI hears
/// the new size (see [`resend_view_size_in`]).
pub fn set_frame_in(win: NativeWindow, x: f64, y: f64, width: f64, height: f64) {
    let h = main_height();
    let frame = objc2_foundation::NSRect::new(
        objc2_foundation::NSPoint::new(x, h - (y + height)),
        objc2_foundation::NSSize::new(width.max(1.), height.max(1.)),
    );
    unsafe {
        let _: () = msg_send![win.0, setFrame: frame, display: true];
    }
}

/// Puts a fitted window at `frame` (points from the main screen's top
/// left), keeping the size it has: its top, bottom or middle (as it fits)
/// where the frame's is, its left edge at the frame's, and inside its
/// screen's usable area. Whichever runs first, this or a fit, the window
/// ends up fitted and in place.
pub fn place_keeping(win: NativeWindow, x: f64, y: f64, h: f64, keep: crate::surface::Fit) {
    let main = main_height();
    unsafe {
        let old: objc2_foundation::NSRect = msg_send![win.0, frame];
        let height = old.size.height;
        // AppKit's y is the bottom edge, up from the bottom of the main screen.
        let (top, bottom) = (main - y, main - (y + h));
        let screen: *mut AnyObject = msg_send![win.0, screen];
        let visible: Option<objc2_foundation::NSRect> = (!screen.is_null()).then(|| msg_send![screen, visibleFrame]);
        let ay = kept_y(top, bottom, height, keep, visible.map(|v| (v.origin.y, v.size.height)));
        let frame = objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(x, ay), old.size);
        let _: () = msg_send![win.0, setFrame: frame, display: true];
    }
}

/// The bottom edge (AppKit's y, bottom-up) of a window `height` tall placed
/// in the span `top`..`bottom` keeping `keep` (its top, bottom or middle),
/// then slid onto `visible` (its screen's usable area: bottom y, height) if
/// it ran off.
fn kept_y(top: f64, bottom: f64, height: f64, keep: crate::surface::Fit, visible: Option<(f64, f64)>) -> f64 {
    use crate::surface::Fit;
    let y = match keep {
        Fit::Start => top - height,
        Fit::End => bottom,
        Fit::Center => (top + bottom) / 2. - height / 2.,
    };
    match visible {
        Some((vy, vh)) => y.max(vy).min(vy + vh - height),
        None => y,
    }
}

/// A window resized to `height` from the span `top`..`bottom`: no taller
/// than `visible`'s height, placed by [`kept_y`]. (bottom y, height)
fn fitted(top: f64, bottom: f64, height: f64, keep: crate::surface::Fit, visible: Option<(f64, f64)>) -> (f64, f64) {
    let height = height.min(visible.map_or(f64::MAX, |v| v.1).max(1.));
    (kept_y(top, bottom, height, keep, visible), height)
}

/// Resizes a window to fit what it draws, keeping one part of it where it
/// is: its top edge (it grows down), its bottom edge (it grows up), or its
/// middle (it grows both ways); then moved to stay on its screen, and never
/// taller than its usable area. From outside GPUI's
/// update, as [`set_frame_in`].
pub fn resize_keeping(win: NativeWindow, width: f64, height: f64, keep: crate::surface::Fit) {
    unsafe {
        let old: objc2_foundation::NSRect = msg_send![win.0, frame];
        let screen: *mut AnyObject = msg_send![win.0, screen];
        // AppKit's y is the bottom edge, up from the bottom of the main screen.
        let visible: Option<objc2_foundation::NSRect> = (!screen.is_null()).then(|| msg_send![screen, visibleFrame]);
        let (top, bottom) = (old.origin.y + old.size.height, old.origin.y);
        // No taller than the usable area; grown from the part kept (top,
        // bottom or middle), then slid back onto the screen if it ran off:
        // a menu near the bottom rises just enough to fit.
        let (y, height) = fitted(top, bottom, height, keep, visible.map(|v| (v.origin.y, v.size.height)));
        let frame = objc2_foundation::NSRect::new(
            objc2_foundation::NSPoint::new(old.origin.x, y),
            objc2_foundation::NSSize::new(width.max(1.), height.max(1.)),
        );
        let _: () = msg_send![win.0, setFrame: frame, display: true];
    }
}

/// Whether a window is on screen and not see-through (a pop-up waiting
/// to fit, or one ordered out, isn't).
pub fn is_shown(win: NativeWindow) -> bool {
    unsafe {
        let visible: bool = msg_send![win.0, isVisible];
        let alpha: f64 = msg_send![win.0, alphaValue];
        visible && alpha > 0.01
    }
}

/// Shows or hides a window by its opacity (it stays on screen, drawing):
/// a pop-up is hidden until it has fitted what it draws.
pub fn set_opaque(win: NativeWindow, shown: bool) {
    unsafe {
        let _: () = msg_send![win.0, setAlphaValue: if shown { 1.0f64 } else { 0.0f64 }];
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut AnyObject;
    fn CGSessionCopyCurrentDictionary() -> *mut AnyObject;
    // Private, long-standing and widely used: the window server connection.
    fn _CGSDefaultConnection() -> i32;
    // Private, long-standing: the macOS Space shown (on the main display).
    fn CGSGetActiveSpace(cid: i32) -> u64;
    fn CGSSetConnectionProperty(cid: i32, target: i32, key: *const AnyObject, value: *const AnyObject) -> i32;
}

/// Lets Managr set the pointer's look (a resize arrow, a hand) while it
/// isn't the active app, which it never is (an agent): macOS otherwise
/// ignores a background app's cursor. Once, at launch.
pub fn allow_background_cursor() {
    unsafe {
        let cid = _CGSDefaultConnection();
        let key = objc2_foundation::NSString::from_str("SetsCursorInBackground");
        let yes: *mut AnyObject = msg_send![objc2::class!(NSNumber), numberWithBool: true];
        let err = CGSSetConnectionProperty(cid, cid, &*key as *const _ as *const AnyObject, yes);
        if err != 0 {
            eprintln!("managr: cannot set the cursor in the background ({err})");
        }
    }
}

/// The window server id of `pid`'s frontmost normal window, read straight
/// from the window server (Accessibility's focus can lag between two
/// windows of one app).
pub fn front_window_of(pid: i32) -> Option<u32> {
    const ON_SCREEN_ONLY: u32 = 1;
    const EXCLUDE_DESKTOP: u32 = 16;
    unsafe {
        let list = CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0);
        if list.is_null() {
            return None;
        }
        let key = |k: &str| objc2_foundation::NSString::from_str(k);
        let (k_pid, k_layer, k_num) = (key("kCGWindowOwnerPID"), key("kCGWindowLayer"), key("kCGWindowNumber"));
        let n: usize = msg_send![list, count];
        let mut found = None;
        // Front to back.
        for i in 0..n {
            let d: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let num = |k: &objc2_foundation::NSString| -> i64 {
                let v: *mut AnyObject = msg_send![d, objectForKey: k];
                if v.is_null() { -1 } else { msg_send![v, longLongValue] }
            };
            if num(&k_pid) == pid as i64 && num(&k_layer) == 0 {
                found = u32::try_from(num(&k_num)).ok();
                break;
            }
        }
        let _: () = msg_send![list, release];
        found
    }
}

/// The window server ids of every window on screen now (ordered in), for
/// the window reader. Callable from any thread.
pub fn on_screen_windows() -> std::collections::HashSet<u32> {
    const ON_SCREEN_ONLY: u32 = 1;
    const EXCLUDE_DESKTOP: u32 = 16;
    let mut out = std::collections::HashSet::new();
    unsafe {
        let list = CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0);
        if list.is_null() {
            return out;
        }
        let k_num = objc2_foundation::NSString::from_str("kCGWindowNumber");
        let n: usize = msg_send![list, count];
        for i in 0..n {
            let d: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let v: *mut AnyObject = msg_send![d, objectForKey: &*k_num];
            if !v.is_null() {
                let id: i64 = msg_send![v, longLongValue];
                if let Ok(id) = u32::try_from(id) {
                    out.insert(id);
                }
            }
        }
        let _: () = msg_send![list, release];
    }
    out
}

/// Whether this login session's screen is locked (or the session is
/// switched out): then macOS answers no Accessibility reads of other apps'
/// windows. Any thread.
pub fn screen_locked() -> bool {
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            // No window server session at all: nothing can be read.
            return true;
        }
        let flag = |key: &str| -> Option<bool> {
            let key = objc2_foundation::NSString::from_str(key);
            let v: *mut AnyObject = msg_send![session, objectForKey: &*key];
            if v.is_null() {
                return None;
            }
            let b: bool = msg_send![v, boolValue];
            Some(b)
        };
        let locked = flag("CGSSessionScreenIsLocked").unwrap_or(false) || flag("kCGSSessionOnConsoleKey") == Some(false);
        let _: () = msg_send![session, release];
        locked
    }
}

/// The macOS Space shown now, as the window server numbers it. Any thread.
pub fn active_space() -> u64 {
    unsafe { CGSGetActiveSpace(_CGSDefaultConnection()) }
}

/// The pid of the app in front, if any.
pub fn frontmost_pid() -> Option<i32> {
    unsafe {
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let app: *mut AnyObject = msg_send![ws, frontmostApplication];
        if app.is_null() {
            return None;
        }
        let pid: i32 = msg_send![app, processIdentifier];
        Some(pid)
    }
}

/// A mod's icon as a 1024-point SVG: its Lucide glyph, light, on Managr's
/// dark rounded square (the size and corner of a macOS app icon). For the
/// Dock while a tile runs (set_icon) and the .icns of its app
/// (icons::mod_icns). None for an icon Managr doesn't ship.
pub fn icon_picture(icon: &str) -> Option<String> {
    let svg = crate::assets::icon_svg(icon)?;
    // The glyph's own shapes, between its <svg …> and </svg>.
    let body = svg.split_once('>').and_then(|(_, rest)| rest.split_once("<svg").map(|(_, r)| r)).and_then(|r| r.split_once('>')).map(|(_, r)| r.rsplit_once("</svg>").map_or(r, |(b, _)| b))?;
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024"><rect x="100" y="100" width="824" height="824" rx="185" fill="#2d3135"/><g transform="translate(272 272) scale(20)" fill="none" stroke="#f6f3eb" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"##
    ))
}

/// Gives this process its own icon in ⌘-Tab and the Dock (a tile,
/// Preferences): a Lucide glyph on Managr's dark rounded square. Its name
/// stays the bundle's ("Managr"): ⌘-Tab reads only that. Set once it's a
/// regular app (becoming one resets it).
pub fn set_icon(icon: &str) {
    unsafe {
        let Some(picture) = icon_picture(icon) else { return };
        let data = objc2_foundation::NSData::with_bytes(picture.as_bytes());
        let image: *mut AnyObject = msg_send![objc2::class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: &*data];
        if image.is_null() {
            eprintln!("managr: cannot draw the icon {icon:?}");
            return;
        }
        let app: *mut AnyObject = msg_send![objc2::class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setApplicationIconImage: image];
    }
}

/// Managr.app: the bundle the running executable is in, or for a tile or
/// helper (its own app in Application Support, running a signed copy of
/// Managr's program), the Managr.app its Info.plist names.
pub fn app_bundle() -> Option<std::path::PathBuf> {
    if let Some(managr) = crate::mods::helpers_managr() {
        return Some(managr);
    }
    let exe = std::env::current_exe().ok()?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(|a| a.to_path_buf())
}

/// Moves `path` to the Trash (NSFileManager: on its own volume's, and
/// Finder can put it back). Never deletes.
pub fn trash(path: &std::path::Path) -> Result<(), String> {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_foundation::NSString;
    let ns = NSString::from_str(&path.to_string_lossy());
    let ok: bool = unsafe {
        let url: *mut AnyObject = msg_send![objc2::class!(NSURL), fileURLWithPath: &*ns];
        let fm: *mut AnyObject = msg_send![objc2::class!(NSFileManager), defaultManager];
        // NSURL ** and NSError **: neither wanted.
        let none: *mut *mut AnyObject = std::ptr::null_mut();
        msg_send![fm, trashItemAtURL: url, resultingItemURL: none, error: none]
    };
    if ok { Ok(()) } else { Err(format!("couldn't move {} to the Trash", path.display())) }
}

/// Ends this process at once, skipping the teardown of per-thread storage:
/// herdr's runtime touches storage already gone while it's dropped there,
/// and the process aborts ("quit unexpectedly"). For tiles and Preferences,
/// once their window has closed and nothing is left to save.
pub fn exit_now() -> ! {
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    unsafe { _exit(0) }
}

/// An exclusive lock on a file (made if missing), shared by every process
/// that asks for the same path: held until the returned file closes. With
/// `wait` false, None when someone else holds it.
pub fn lock_file(path: &std::path::Path, wait: bool) -> Option<std::fs::File> {
    unsafe extern "C" {
        fn flock(fd: i32, op: i32) -> i32;
    }
    const EXCLUSIVE: i32 = 2;
    const NO_WAIT: i32 = 4;
    use std::os::fd::AsRawFd;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
    let op = if wait { EXCLUSIVE } else { EXCLUSIVE | NO_WAIT };
    (unsafe { flock(file.as_raw_fd(), op) } == 0).then_some(file)
}

/// Brings the running app with this bundle id forward. False when none is.
pub fn activate_bundle(bundle_id: &str) -> bool {
    unsafe {
        let id = objc2_foundation::NSString::from_str(bundle_id);
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        if n == 0 {
            return false;
        }
        let app: *mut AnyObject = msg_send![apps, objectAtIndex: 0usize];
        const ALL_WINDOWS: usize = 1 << 0;
        let _: bool = msg_send![app, activateWithOptions: ALL_WINDOWS];
        true
    }
}

/// Ends every running app with this bundle id whose bundle is inside
/// `dir` (one Managr made there), at once, and waits up to 2 s for each to
/// go. How many there were.
pub fn force_quit_in(bundle_id: &str, dir: &std::path::Path) -> usize {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let mut ended = Vec::new();
    unsafe {
        let id = objc2_foundation::NSString::from_str(bundle_id);
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let url: *mut AnyObject = msg_send![app, bundleURL];
            if url.is_null() {
                continue;
            }
            let path: *mut AnyObject = msg_send![url, path];
            if path.is_null() {
                continue;
            }
            let utf8: *const std::ffi::c_char = msg_send![path, UTF8String];
            if utf8.is_null() {
                continue;
            }
            let at = std::path::PathBuf::from(std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned());
            if !at.starts_with(&dir) {
                continue;
            }
            let pid: i32 = msg_send![app, processIdentifier];
            let _: bool = msg_send![app, forceTerminate];
            ended.push(pid);
        }
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // By pid: NSRunningApplication's own state changes only on the main
    // thread's run loop, and this may run elsewhere.
    for &pid in &ended {
        while std::time::Instant::now() < until {
            if pid <= 0 || unsafe { kill(pid, 0) } != 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    ended.len()
}

/// The bundle id of the app running as `pid`, if it's an app.
pub fn bundle_of_pid(pid: i32) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    unsafe {
        let app: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        if app.is_null() {
            return None;
        }
        let bundle: *mut AnyObject = msg_send![app, bundleIdentifier];
        ns_text(bundle)
    }
}

/// Whether an app with this bundle id is running.
pub fn is_running(bundle_id: &str) -> bool {
    unsafe {
        let id = objc2_foundation::NSString::from_str(bundle_id);
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        n > 0
    }
}

/// Quits the running Managr (not tiles or Preferences: their apps have ids
/// of their own) and opens it again a moment later.
pub fn relaunch_managr() {
    unsafe {
        let id = objc2_foundation::NSString::from_str("dev.irrg.managr");
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let _: bool = msg_send![app, terminate];
        }
    }
    if let Some(app) = app_bundle() {
        let _ = std::process::Command::new("sh").arg("-c").arg(format!("sleep 2; open -g '{}'", app.display())).spawn();
    }
}

/// Hides a window's traffic-light buttons (close, minimize, zoom), for
/// windows that draw their own controls.
pub fn hide_window_buttons(window: &gpui::Window) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        for kind in 0usize..3 {
            let button: *mut AnyObject = msg_send![w, standardWindowButton: kind];
            if !button.is_null() {
                let _: () = msg_send![button, setHidden: true];
            }
        }
    }
}


/// The smallest a window's content may be resized to, in points (a tile,
/// once it has fitted its content).
pub fn set_min_size(window: &gpui::Window, width: f64, height: f64) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        let _: () = msg_send![w, setContentMinSize: objc2_foundation::NSSize::new(width.max(1.), height.max(1.))];
    }
}

/// Shows or hides a window (the rail, when it's switched off).
pub fn set_visible(window: &gpui::Window, visible: bool) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        if visible {
            let _: () = msg_send![w, orderFrontRegardless];
        } else {
            let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
        }
    }
}


#[cfg(test)]
mod approval {
    use super::*;

    #[test]
    fn frames_overlap_only_when_they_share_area() {
        let a = (100., 100., 400., 300.);
        assert!(overlaps(a, (450., 350., 100., 100.)));
        assert!(overlaps(a, (0., 0., 2000., 2000.)));
        // Touching edges, or beside it: clear.
        assert!(!overlaps(a, (500., 100., 50., 50.)));
        assert!(!overlaps(a, (100., 400., 400., 10.)));
        assert!(!overlaps(a, (0., 0., 0., 0.)));
    }

    #[test]
    fn approval_windows_sit_above_every_surface() {
        assert!(APPROVAL_WINDOW_LEVEL > STATUS_WINDOW_LEVEL);
    }
}

#[cfg(test)]
mod keeping {
    use super::*;
    use crate::surface::Fit;

    // A screen whose usable area runs from y 0 up to 1000.
    const V: Option<(f64, f64)> = Some((0., 1000.));

    #[test]
    fn grows_from_the_part_kept() {
        // A 100-tall window at 500..600 grows to 200.
        assert_eq!(fitted(600., 500., 200., Fit::Start, V), (400., 200.));
        assert_eq!(fitted(600., 500., 200., Fit::End, V), (500., 200.));
        assert_eq!(fitted(600., 500., 200., Fit::Center, V), (450., 200.));
        assert_eq!(fitted(600., 500., 200., Fit::Start, None), (400., 200.));
    }

    #[test]
    fn slides_back_on_screen() {
        // Near the bottom, growing down: rises just enough.
        assert_eq!(fitted(150., 50., 300., Fit::Start, V), (0., 300.));
        // Near the top, growing up: comes down just enough.
        assert_eq!(fitted(990., 890., 300., Fit::End, V), (700., 300.));
        assert_eq!(kept_y(990., 890., 300., Fit::Center, V), 700.);
        assert_eq!(kept_y(60., 10., 300., Fit::Center, V), 0.);
    }

    #[test]
    fn never_taller_than_the_usable_area() {
        for keep in [Fit::Start, Fit::End, Fit::Center] {
            assert_eq!(fitted(600., 500., 5000., keep, Some((40., 900.))), (40., 900.));
        }
    }
}
