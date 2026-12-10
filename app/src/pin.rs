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
        // Panels hide when their app stops being frontmost; the rail never should.
        let _: () = msg_send![ns_window, setHidesOnDeactivate: false];
        let _: () = msg_send![ns_window, setLevel: STATUS_WINDOW_LEVEL];
        let _: () = msg_send![
            ns_window,
            setCollectionBehavior: CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE | FULL_SCREEN_AUXILIARY
        ];
    }
}
