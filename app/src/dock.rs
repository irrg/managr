//! The badges apps put on their Dock icons (Mail's unread count, "!" and
//! the like), read from the Dock through Accessibility: each Dock item has
//! its app's title and, when badged, an `AXStatusLabel`.
//!
//! For now a probe: what it finds is logged once at launch, to see whether
//! the Dock reports badges at all (and still does when hidden).

use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_core_foundation::CFString;
use rift_wm::sys::axuielement::AXUIElement;

/// The Dock's process id, if it's running.
fn dock_pid() -> Option<i32> {
    unsafe {
        let id = objc2_foundation::NSString::from_str("com.apple.dock");
        let apps: *mut AnyObject = msg_send![objc2::class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![apps, count];
        if n == 0 {
            return None;
        }
        let app: *mut AnyObject = msg_send![apps, objectAtIndex: 0usize];
        let pid: i32 = msg_send![app, processIdentifier];
        Some(pid)
    }
}

/// (item title, badge) for every Dock item that shows a badge.
pub fn badges() -> Result<Vec<(String, String)>, String> {
    let dock = AXUIElement::application(dock_pid().ok_or("the Dock isn't running")?);
    let mut out = Vec::new();
    for list in dock.children().map_err(|e| format!("the Dock: {e}"))? {
        for item in list.children().unwrap_or_default() {
            let badge = item
                .attribute("AXStatusLabel")
                .ok()
                .flatten()
                .and_then(|v| v.downcast::<CFString>().ok())
                .map(|s| s.to_string());
            if let Some(badge) = badge {
                out.push((item.title().unwrap_or_default(), badge));
            }
        }
    }
    Ok(out)
}

/// Logs the Dock's badges once, a few seconds after launch.
pub fn probe() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        match badges() {
            Ok(list) if list.is_empty() => eprintln!("managr: dock probe: no badges"),
            Ok(list) => {
                for (title, badge) in list {
                    eprintln!("managr: dock probe: {title}: {badge}");
                }
            }
            Err(e) => eprintln!("managr: dock probe: {e}"),
        }
    });
}
