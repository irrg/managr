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
