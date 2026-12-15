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

fn ns_window(window: &gpui::Window) -> Option<*mut AnyObject> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return None };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    let w: *mut AnyObject = unsafe { msg_send![view, window] };
    (!w.is_null()).then_some(w)
}

/// The pointer's y, measured down from the top of the primary screen.
pub fn mouse_y_from_top(screen_height: f64) -> f64 {
    let p: objc2_foundation::NSPoint = unsafe { msg_send![objc2::class!(NSEvent), mouseLocation] };
    screen_height - p.y
}

/// The pointer's x in screen points, from the primary display's left edge.
pub fn mouse_x() -> f64 {
    let p: objc2_foundation::NSPoint = unsafe { msg_send![objc2::class!(NSEvent), mouseLocation] };
    p.x
}

/// While true, clicks pass through the whole window to what is underneath.
pub fn set_click_through(window: &gpui::Window, through: bool) {
    if let Some(w) = ns_window(window) {
        let _: () = unsafe { msg_send![w, setIgnoresMouseEvents: through] };
    }
}

// Blur behind the rail and the column.
//
// GPUI draws into one Metal-backed view, so the blur lives beside it: the
// window's content view becomes a plain container holding blur views, with
// GPUI's view on top. GPUI paints the tint; these only blur what's behind
// the window.

thread_local! {
    static CONTAINER: std::cell::Cell<*mut AnyObject> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

fn container(window: *mut AnyObject) -> Option<*mut AnyObject> {
    let existing = CONTAINER.get();
    if !existing.is_null() {
        return Some(existing);
    }
    unsafe {
        let gpui_view: *mut AnyObject = msg_send![window, contentView];
        if gpui_view.is_null() {
            return None;
        }
        let frame: objc2_foundation::NSRect = msg_send![gpui_view, frame];
        let c: *mut AnyObject = msg_send![objc2::class!(NSView), alloc];
        let c: *mut AnyObject = msg_send![c, initWithFrame: frame];
        // Keep GPUI's view alive while it moves into the container.
        let _: *mut AnyObject = msg_send![gpui_view, retain];
        let _: () = msg_send![window, setContentView: c];
        let _: () = msg_send![c, addSubview: gpui_view];
        let _: () = msg_send![gpui_view, setFrame: frame];
        const WIDTH_HEIGHT_SIZABLE: usize = 2 | 16;
        let _: () = msg_send![gpui_view, setAutoresizingMask: WIDTH_HEIGHT_SIZABLE];
        // Appearance follows the system (light or dark).
        CONTAINER.set(c);
        Some(c)
    }
}

/// GPUI's view inside the container (the one that isn't a blur panel).
fn gpui_view_in(container: *mut AnyObject) -> *mut AnyObject {
    unsafe {
        let subviews: *mut AnyObject = msg_send![container, subviews];
        let n: usize = msg_send![subviews, count];
        for i in 0..n {
            let v: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
            let mut is_blur: bool = msg_send![v, isKindOfClass: objc2::class!(NSVisualEffectView)];
            if let Some(glass) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
                let is_glass: bool = msg_send![v, isKindOfClass: glass];
                is_blur |= is_glass;
            }
            if !is_blur {
                return v;
            }
        }
        std::ptr::null_mut()
    }
}


#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut AnyObject;
}

/// The window server id of `pid`'s frontmost normal window, read straight
/// from the window server (Rift's own focus can lag between two windows of
/// one app).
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

thread_local! {
    // The Liquid Glass behind the open popover, and the rect it was made for.
    static POPOVER_GLASS: std::cell::Cell<(*mut AnyObject, [f64; 5])> =
        const { std::cell::Cell::new((std::ptr::null_mut(), [f64::NAN; 5])) };
    // The Liquid Glass behind the rail.
    static RAIL_GLASS: std::cell::Cell<(*mut AnyObject, [f64; 5])> =
        const { std::cell::Cell::new((std::ptr::null_mut(), [f64::NAN; 5])) };
}

/// Puts Liquid Glass behind the rail at `rect`, like [`set_popover_glass`].
pub fn set_rail_glass(window: &gpui::Window, rect: Option<[f64; 5]>) {
    RAIL_GLASS.with(|slot| place_glass(slot, window, rect));
}


/// Puts Liquid Glass behind the popover at `rect` (x, y from the top, width,
/// height, corner radius, in window points), or removes it with `None`.
///
/// Glass samples what's behind it when it's made and doesn't re-sample when
/// resized, so a new size gets a new view.
pub fn set_popover_glass(window: &gpui::Window, rect: Option<[f64; 5]>) {
    POPOVER_GLASS.with(|slot| place_glass(slot, window, rect));
}

/// Liquid Glass's view class: there from macOS 26, unless the rail's
/// `liquid_glass` setting is off.
fn glass_class() -> Option<&'static objc2::runtime::AnyClass> {
    thread_local! {
        // The setting, read at most once a second (this runs every frame).
        static WANTED: std::cell::Cell<Option<(std::time::Instant, bool)>> = const { std::cell::Cell::new(None) };
    }
    let wanted = WANTED.with(|cell| match cell.get() {
        Some((at, wanted)) if at.elapsed() < std::time::Duration::from_secs(1) => wanted,
        _ => {
            let wanted = crate::settings::get("rail", "liquid_glass").and_then(|v| v.as_bool()) != Some(false);
            cell.set(Some((std::time::Instant::now(), wanted)));
            wanted
        }
    });
    wanted.then(|| objc2::runtime::AnyClass::get(c"NSGlassEffectView")).flatten()
}

/// Whether `view` is Liquid Glass (not the older blur).
fn is_glass(view: *mut AnyObject) -> bool {
    match objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
        Some(class) => unsafe { msg_send![view, isKindOfClass: class] },
        None => false,
    }
}

fn place_glass(slot: &std::cell::Cell<(*mut AnyObject, [f64; 5])>, window: &gpui::Window, rect: Option<[f64; 5]>) {
    let Some(w) = ns_window(window) else { return };
    let Some(c) = container(w) else { return };
    unsafe {
        let (old, last) = slot.get();
        let same = |a: [f64; 5], b: [f64; 5]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5);
        if let Some(r) = rect
            && !old.is_null()
            && same(r, last)
            && is_glass(old) == glass_class().is_some()
        {
            return;
        }
        let bounds: objc2_foundation::NSRect = msg_send![c, bounds];
        let new = match rect {
            None => std::ptr::null_mut(),
            Some([x, y, width, height, radius]) => {
                let frame = objc2_foundation::NSRect::new(
                    objc2_foundation::NSPoint::new(x, bounds.size.height - y - height),
                    objc2_foundation::NSSize::new(width, height),
                );
                // Only moved: keep the view (and its sampling).
                if !old.is_null() && (last[2] - width).abs() < 0.5 && (last[3] - height).abs() < 0.5 && is_glass(old) == glass_class().is_some() {
                    let _: () = msg_send![old, setFrame: frame];
                    slot.set((old, [x, y, width, height, radius]));
                    return;
                }
                let v = match glass_class() {
                    // Liquid Glass (macOS 26 and later).
                    Some(class) => {
                        let v: *mut AnyObject = msg_send![class, alloc];
                        let v: *mut AnyObject = msg_send![v, initWithFrame: frame];
                        let _: () = msg_send![v, setCornerRadius: radius];
                        v
                    }
                    // The frosted blur macOS had before: behind-window
                    // blending (0), always active (1), the popover material (6).
                    None => {
                        let v: *mut AnyObject = msg_send![objc2::class!(NSVisualEffectView), alloc];
                        let v: *mut AnyObject = msg_send![v, initWithFrame: frame];
                        let _: () = msg_send![v, setBlendingMode: 0isize];
                        let _: () = msg_send![v, setState: 1isize];
                        let _: () = msg_send![v, setMaterial: 6isize];
                        let _: () = msg_send![v, setWantsLayer: true];
                        let layer: *mut AnyObject = msg_send![v, layer];
                        if !layer.is_null() {
                            let _: () = msg_send![layer, setCornerRadius: radius];
                            let _: () = msg_send![layer, setMasksToBounds: true];
                        }
                        v
                    }
                };
                // Under GPUI's view.
                let _: () = msg_send![c, addSubview: v, positioned: -1isize, relativeTo: gpui_view_in(c)];
                v
            }
        };
        if !old.is_null() {
            let _: () = msg_send![old, removeFromSuperview];
            let _: () = msg_send![old, release];
        }
        slot.set((new, rect.unwrap_or([f64::NAN; 5])));
    }
}

/// Managr's bundle id (the rail's, and every tile's).
pub const MANAGR: &str = "dev.irrg.managr";

/// Running apps that show in the Dock (regular activation policy), as
/// (name, bundle id), in launch order. Managr itself is left out.
pub fn running_apps() -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let apps: *mut AnyObject = msg_send![ws, runningApplications];
        let n: usize = msg_send![apps, count];
        let me = std::process::id() as i32;
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let policy: isize = msg_send![app, activationPolicy];
            let pid: i32 = msg_send![app, processIdentifier];
            if policy != 0 || pid == me {
                continue;
            }
            let text = |s: *mut AnyObject| -> Option<String> {
                if s.is_null() {
                    return None;
                }
                let utf8: *const std::ffi::c_char = msg_send![s, UTF8String];
                (!utf8.is_null()).then(|| std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())
            };
            let name: *mut AnyObject = msg_send![app, localizedName];
            let bundle: *mut AnyObject = msg_send![app, bundleIdentifier];
            if let (Some(name), Some(bundle)) = (text(name), text(bundle)) {
                // Managr's tiles are their own processes; they show as tiles,
                // never as a "Managr" app.
                if bundle != MANAGR {
                    out.push((name, bundle));
                }
            }
        }
    }
    out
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

/// Places the rail's window on its screen: along the left or right edge,
/// from the Dock (if it's shown) up to the menu bar, `side_width` wide; or
/// along the bottom, the full width, `bottom_height` tall.
pub fn place_rail_in(win: NativeWindow, right: bool, bottom: bool, side_width: f64, bottom_height: f64) {
    let w = win.0;
    unsafe {
        let screen: *mut AnyObject = msg_send![w, screen];
        if screen.is_null() {
            return;
        }
        let full: objc2_foundation::NSRect = msg_send![screen, frame];
        let visible: objc2_foundation::NSRect = msg_send![screen, visibleFrame];
        // Up to the menu bar, a point under it, closing the gap macOS leaves.
        let top = visible.origin.y + visible.size.height + 1.;
        let mut frame = visible;
        if bottom {
            frame.origin.x = full.origin.x;
            frame.size.width = full.size.width;
            frame.size.height = bottom_height;
        } else {
            frame.origin.x = if right { full.origin.x + full.size.width - side_width } else { full.origin.x };
            frame.size.width = side_width;
            frame.size.height = top - visible.origin.y;
        }
        let _: () = msg_send![w, setFrame: frame, display: true];
    }
}


/// The window's screen, whole and without the menu bar and Dock, as
/// (x, y, width, height) twice: it changes with the resolution (screen
/// sharing, a display plugged in) and the Dock.
pub fn screen_frames(window: &gpui::Window) -> Option<[f64; 8]> {
    let w = ns_window(window)?;
    unsafe {
        let screen: *mut AnyObject = msg_send![w, screen];
        if screen.is_null() {
            return None;
        }
        let f: objc2_foundation::NSRect = msg_send![screen, frame];
        let v: objc2_foundation::NSRect = msg_send![screen, visibleFrame];
        Some([f.origin.x, f.origin.y, f.size.width, f.size.height, v.origin.x, v.origin.y, v.size.width, v.size.height])
    }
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

/// Resizes a window to fit what it draws, keeping its top edge where it is
/// (or, `end`, its bottom edge: it grows upward), and never past its
/// screen's usable area from that edge. From outside GPUI's update, as
/// [`set_frame_in`].
pub fn resize_keeping(win: NativeWindow, width: f64, height: f64, end: bool) {
    unsafe {
        let old: objc2_foundation::NSRect = msg_send![win.0, frame];
        let screen: *mut AnyObject = msg_send![win.0, screen];
        // AppKit's y is the bottom edge, up from the bottom of the main screen.
        let room = if screen.is_null() {
            f64::MAX
        } else {
            let visible: objc2_foundation::NSRect = msg_send![screen, visibleFrame];
            if end {
                visible.origin.y + visible.size.height - old.origin.y
            } else {
                old.origin.y + old.size.height - visible.origin.y
            }
        };
        let height = height.min(room.max(1.));
        let y = if end { old.origin.y } else { old.origin.y + old.size.height - height };
        let frame = objc2_foundation::NSRect::new(
            objc2_foundation::NSPoint::new(old.origin.x, y),
            objc2_foundation::NSSize::new(width.max(1.), height.max(1.)),
        );
        let _: () = msg_send![win.0, setFrame: frame, display: true];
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

/// The size of GPUI's view as AppKit has it, in points.
pub fn view_size(window: &gpui::Window) -> Option<(f64, f64)> {
    let w = ns_window(window)?;
    unsafe {
        let content: *mut AnyObject = msg_send![w, contentView];
        let view = gpui_view_in(content);
        let view = if view.is_null() { content } else { view };
        let f: objc2_foundation::NSRect = msg_send![view, frame];
        Some((f.size.width, f.size.height))
    }
}

/// Makes GPUI hear its view's size again: GPUI learns a new size only
/// when its view is resized, and can drop that report if it arrives while
/// GPUI is busy (moving the rail to or from the bottom, for one); after
/// that, the view already has its size and GPUI is never told. Resizing it
/// a point and back reports it again.
///
/// Call it from outside GPUI's update (a spawned task): inside one, GPUI
/// can't take the report and drops it again.
pub fn resend_view_size_in(win: NativeWindow) {
    let w = win.0;
    unsafe {
        let content: *mut AnyObject = msg_send![w, contentView];
        let view = gpui_view_in(content);
        if view.is_null() {
            return;
        }
        let f: objc2_foundation::NSRect = msg_send![view, frame];
        let off = objc2_foundation::NSSize::new(f.size.width, (f.size.height - 1.).max(1.));
        let _: () = msg_send![view, setFrameSize: off];
        let _: () = msg_send![view, setFrameSize: f.size];
    }
}
