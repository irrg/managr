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

/// Pointer position in screen points, measured from the left edge of the
/// primary display (AppKit's coordinates).
/// The pointer's y, measured down from the top of the primary screen.
pub fn mouse_y_from_top(screen_height: f64) -> f64 {
    let p: objc2_foundation::NSPoint = unsafe { msg_send![objc2::class!(NSEvent), mouseLocation] };
    screen_height - p.y
}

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
    static GLASS: std::cell::RefCell<Vec<(*mut AnyObject, [f64; 6])>> = const { std::cell::RefCell::new(Vec::new()) };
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

/// Places blur panels at `rects` (x, y from the top, width, height, blur
/// strength 0 to 1, corner radius, in window points), reusing views; extra
/// views are hidden. Later panels sit above earlier ones.
///
/// The blur is AppKit's behind-window material. Its radius is fixed, so the
/// strength is how much of it shows: at 0.5, half blurred and half sharp.
pub fn set_glass(window: &gpui::Window, rects: &[[f64; 6]]) {
    let Some(w) = ns_window(window) else { return };
    let Some(c) = container(w) else { return };
    unsafe {
        let bounds: objc2_foundation::NSRect = msg_send![c, bounds];
        GLASS.with_borrow_mut(|views| {
            while views.len() < rects.len() {
                let v: *mut AnyObject = msg_send![objc2::class!(NSVisualEffectView), alloc];
                let v: *mut AnyObject = msg_send![v, initWithFrame: objc2_foundation::NSRect::ZERO];
                // Behind-window blending (0), always active (1), the
                // full-screen-UI material (15): a plain blur with little tint.
                let _: () = msg_send![v, setBlendingMode: 0isize];
                let _: () = msg_send![v, setState: 1isize];
                let _: () = msg_send![v, setMaterial: 15isize];
                let _: () = msg_send![v, setWantsLayer: true];
                // Above the earlier panels, below GPUI's view (the last subview).
                let gpui_view: *mut AnyObject = msg_send![w, contentView];
                let subviews: *mut AnyObject = msg_send![gpui_view, subviews];
                let _ = subviews;
                let _: () = msg_send![c, addSubview: v, positioned: -1isize, relativeTo: gpui_view_in(c)];
                views.push((v, [f64::NAN; 6]));
            }
            for (i, (v, last)) in views.iter_mut().enumerate() {
                match rects.get(i) {
                    Some(r) if r != last => {
                        let [x, y, width, height, blur, radius] = *r;
                        let layer: *mut AnyObject = msg_send![*v, layer];
                        if !layer.is_null() {
                            let _: () = msg_send![layer, setCornerRadius: radius];
                            let _: () = msg_send![layer, setMasksToBounds: radius > 0.];
                        }
                        let frame = objc2_foundation::NSRect::new(
                            objc2_foundation::NSPoint::new(x, bounds.size.height - y - height),
                            objc2_foundation::NSSize::new(width, height),
                        );
                        let _: () = msg_send![*v, setFrame: frame];
                        let _: () = msg_send![*v, setAlphaValue: blur.clamp(0., 1.)];
                        let _: () = msg_send![*v, setHidden: false];
                        *last = *r;
                    }
                    Some(_) => {}
                    None if !last[0].is_nan() => {
                        let _: () = msg_send![*v, setHidden: true];
                        *last = [f64::NAN; 6];
                    }
                    None => {}
                }
            }
        });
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

/// Grows the window upward to `top` points from the top of the primary
/// screen. AppKit keeps new windows out of the menu bar's area, which leaves
/// a 1pt gap under it on some Macs.
pub fn extend_to_top(window: &gpui::Window, top: f64) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        let screen: *mut AnyObject = msg_send![w, screen];
        if screen.is_null() {
            return;
        }
        let full: objc2_foundation::NSRect = msg_send![screen, frame];
        let mut frame: objc2_foundation::NSRect = msg_send![w, frame];
        let want_top = full.origin.y + full.size.height - top;
        let have_top = frame.origin.y + frame.size.height;
        if want_top > have_top {
            frame.size.height += want_top - have_top;
            let _: () = msg_send![w, setFrame: frame, display: true];
        }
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

/// Whether this macOS has Liquid Glass (NSGlassEffectView, macOS 26+).
pub fn has_liquid_glass() -> bool {
    objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some()
}

/// Puts Liquid Glass behind the popover at `rect` (x, y from the top, width,
/// height, corner radius, in window points), or removes it with `None`.
///
/// Glass samples what's behind it when it's made and doesn't re-sample when
/// resized, so a new size gets a new view. Without Liquid Glass, AppKit's
/// popover material stands in.
pub fn set_popover_glass(window: &gpui::Window, rect: Option<[f64; 5]>) {
    POPOVER_GLASS.with(|slot| place_glass(slot, window, rect));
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
                if !old.is_null() && (last[2] - width).abs() < 0.5 && (last[3] - height).abs() < 0.5 {
                    let _: () = msg_send![old, setFrame: frame];
                    slot.set((old, [x, y, width, height, radius]));
                    return;
                }
                let v: *mut AnyObject = if let Some(class) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
                    let v: *mut AnyObject = msg_send![class, alloc];
                    let v: *mut AnyObject = msg_send![v, initWithFrame: frame];
                    let _: () = msg_send![v, setCornerRadius: radius];
                    v
                } else {
                    let v: *mut AnyObject = msg_send![objc2::class!(NSVisualEffectView), alloc];
                    let v: *mut AnyObject = msg_send![v, initWithFrame: frame];
                    let _: () = msg_send![v, setBlendingMode: 0isize];
                    let _: () = msg_send![v, setState: 1isize];
                    // NSVisualEffectMaterialPopover.
                    let _: () = msg_send![v, setMaterial: 6isize];
                    let _: () = msg_send![v, setWantsLayer: true];
                    let layer: *mut AnyObject = msg_send![v, layer];
                    if !layer.is_null() {
                        let _: () = msg_send![layer, setCornerRadius: radius];
                        let _: () = msg_send![layer, setMasksToBounds: true];
                    }
                    v
                };
                // Under GPUI's view, above the rail's blur.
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

/// Running apps that show in the Dock (regular activation policy), as
/// (name, bundle id), in launch order. Sidestep itself is left out.
/// Sidestep's bundle id (the rail's, and every tile's).
pub const SIDESTEP: &str = "dev.irrg.sidestep";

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
                // Sidestep's tiles are their own processes; they show as tiles,
                // never as a "Sidestep" app.
                if bundle != SIDESTEP {
                    out.push((name, bundle));
                }
            }
        }
    }
    out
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
                eprintln!("sidestep: macOS refused to {} {bundle}", if matches!(command, AppCommand::Hide) { "hide" } else { "quit" });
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

/// Places the rail's window on its screen: along the left or right edge,
/// from the Dock (if it's shown) up to the menu bar, `side_width` wide; or
/// along the bottom, the full width, `bottom_height` tall.
pub fn place_rail(window: &gpui::Window, right: bool, bottom: bool, side_width: f64, bottom_height: f64) {
    let Some(w) = ns_window(window) else { return };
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

/// Moves the window to the left or right edge of its screen's usable area.
pub fn place_on_side(window: &gpui::Window, right: bool) {
    let Some(w) = ns_window(window) else { return };
    unsafe {
        let screen: *mut AnyObject = msg_send![w, screen];
        if screen.is_null() {
            return;
        }
        let area: objc2_foundation::NSRect = msg_send![screen, frame];
        let mut frame: objc2_foundation::NSRect = msg_send![w, frame];
        frame.origin.x = if right { area.origin.x + area.size.width - frame.size.width } else { area.origin.x };
        let _: () = msg_send![w, setFrame: frame, display: true];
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

/// An app's name and bundle id, from where it's installed (a `.app` path).
pub fn app_at(path: &std::path::Path) -> Option<(String, String)> {
    unsafe {
        let p = objc2_foundation::NSString::from_str(&path.to_string_lossy());
        let bundle: *mut AnyObject = msg_send![objc2::class!(NSBundle), bundleWithPath: &*p];
        if bundle.is_null() {
            return None;
        }
        let id: *mut AnyObject = msg_send![bundle, bundleIdentifier];
        if id.is_null() {
            return None;
        }
        let utf8: *const std::ffi::c_char = msg_send![id, UTF8String];
        let bundle_id = (!utf8.is_null()).then(|| std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())?;
        let name = path.file_stem()?.to_string_lossy().into_owned();
        Some((name, bundle_id))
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
