//! Access to the menu bar's allow list (menubar_hide.rs) without Full Disk
//! Access, Chest's way: you choose that one file in an Open panel, and
//! Managr keeps a security-scoped bookmark to it
//! (`menubar-allow-list.bookmark` in Application Support), opened again at
//! each launch. Only Managr itself does this, never a tile or helper.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::NSString;

/// NSURLBookmarkCreationWithSecurityScope.
const CREATE_SCOPED: usize = 1 << 11;
/// NSURLBookmarkResolutionWithSecurityScope.
const RESOLVE_SCOPED: usize = 1 << 10;

fn bookmark_file() -> std::path::PathBuf {
    crate::mods::support().join("menubar-allow-list.bookmark")
}

/// Whether the panel may offer `path` while looking for `file`: the file
/// itself, or a folder on the way to it.
pub fn enabled(path: &str, file: &str) -> bool {
    let path = path.trim_end_matches('/');
    path.is_empty() || path == file || file.starts_with(&format!("{path}/"))
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ManagrAllowListPanelDelegate"]
    struct PanelDelegate;

    impl PanelDelegate {
        #[unsafe(method(panel:shouldEnableURL:))]
        fn should_enable(&self, _panel: *mut AnyObject, url: *mut AnyObject) -> Bool {
            Bool::new(path_of(url).is_some_and(|p| enabled(&p, &crate::menubar_hide::allow_list_file())))
        }
    }
);

fn path_of(url: *mut AnyObject) -> Option<String> {
    if url.is_null() {
        return None;
    }
    let path: *mut NSString = unsafe { msg_send![url, path] };
    (!path.is_null()).then(|| unsafe { &*path }.to_string())
}

static ASKED: AtomicBool = AtomicBool::new(false);

/// Asks for the panel; Managr's main thread shows it shortly (`take_ask`).
pub fn ask() {
    ASKED.store(true, Ordering::SeqCst);
}

/// Whether the panel was asked for since last time.
pub fn take_ask() -> bool {
    ASKED.swap(false, Ordering::SeqCst)
}

/// Shows the Open panel at the file; chosen, saves a bookmark to it.
/// Main thread only. True when Managr can open the file afterwards.
pub fn show_panel() -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let file = crate::menubar_hide::allow_list_file();
    unsafe {
        // An agent app: brought forward first, or the panel opens behind.
        let app: *mut AnyObject = msg_send![objc2::class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activate];
        let panel: *mut AnyObject = msg_send![objc2::class!(NSOpenPanel), openPanel];
        let url: *mut AnyObject = msg_send![objc2::class!(NSURL), fileURLWithPath: &*NSString::from_str(&file)];
        let _: () = msg_send![panel, setDirectoryURL: url];
        let _: () = msg_send![panel, setCanChooseFiles: true];
        let _: () = msg_send![panel, setCanChooseDirectories: false];
        let _: () = msg_send![panel, setAllowsMultipleSelection: false];
        let _: () = msg_send![panel, setShowsHiddenFiles: true];
        let _: () = msg_send![panel, setMessage: &*NSString::from_str("Choose this file so Managr can hide menu bar items")];
        let _: () = msg_send![panel, setPrompt: &*NSString::from_str("Allow")];
        let delegate: Retained<PanelDelegate> = msg_send![super(PanelDelegate::alloc(mtm).set_ivars(())), init];
        let _: () = msg_send![panel, setDelegate: &*delegate];
        // NSModalResponseOK.
        let response: isize = msg_send![panel, runModal];
        let _: () = msg_send![panel, setDelegate: std::ptr::null_mut::<AnyObject>()];
        if response != 1 {
            return false;
        }
        let chosen: *mut AnyObject = msg_send![panel, URL];
        if path_of(chosen).as_deref() != Some(file.as_str()) {
            eprintln!("managr: the Open panel gave another file than the menu bar's");
            return false;
        }
        let _: Bool = msg_send![chosen, startAccessingSecurityScopedResource];
        save_bookmark(chosen);
    }
    crate::menubar_hide::access_asked();
    crate::menubar_hide::access()
}

unsafe fn save_bookmark(url: *mut AnyObject) {
    unsafe {
        let data: *mut AnyObject = msg_send![url, bookmarkDataWithOptions: CREATE_SCOPED, includingResourceValuesForKeys: std::ptr::null_mut::<AnyObject>(), relativeToURL: std::ptr::null_mut::<AnyObject>(), error: std::ptr::null_mut::<*mut AnyObject>()];
        if data.is_null() {
            eprintln!("managr: cannot bookmark the menu bar's settings file");
            return;
        }
        let len: usize = msg_send![data, length];
        let bytes: *const u8 = msg_send![data, bytes];
        let _ = std::fs::create_dir_all(crate::mods::support());
        if let Err(e) = std::fs::write(bookmark_file(), std::slice::from_raw_parts(bytes, len)) {
            eprintln!("managr: cannot save the menu bar file's bookmark: {e}");
        }
    }
}

/// At launch: if the file can't be opened, opens it through the saved
/// bookmark (kept open for Managr's life), and renews a stale bookmark.
pub fn restore() {
    if crate::menubar_hide::access() {
        return;
    }
    let Ok(saved) = std::fs::read(bookmark_file()) else { return };
    objc2::rc::autoreleasepool(|_| unsafe {
        let data: *mut AnyObject = msg_send![objc2::class!(NSData), dataWithBytes: saved.as_ptr(), length: saved.len()];
        let mut stale = Bool::NO;
        let url: *mut AnyObject = msg_send![objc2::class!(NSURL), URLByResolvingBookmarkData: data, options: RESOLVE_SCOPED, relativeToURL: std::ptr::null_mut::<AnyObject>(), bookmarkDataIsStale: &mut stale, error: std::ptr::null_mut::<*mut AnyObject>()];
        if url.is_null() {
            eprintln!("managr: the menu bar file's bookmark won't resolve; choose the file again in Preferences");
            return;
        }
        // Never stopped: Managr reads and writes it while it runs.
        let started: Bool = msg_send![url, startAccessingSecurityScopedResource];
        if !started.as_bool() {
            eprintln!("managr: the menu bar file's bookmark didn't open it");
        }
        if stale.as_bool() {
            save_bookmark(url);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_offers_only_the_file_and_its_folders() {
        let f = "/Users/x/Library/Group Containers/group.com.apple.controlcenter/Library/Preferences/group.com.apple.controlcenter.plist";
        assert!(enabled(f, f));
        assert!(enabled("/Users/x/Library", f));
        assert!(enabled("/Users/x/Library/Group Containers/", f));
        assert!(enabled("/", f));
        assert!(!enabled("/Users/x/Library/Group", f));
        assert!(!enabled("/Users/x/Library/Group Containers/group.com.apple.controlcenter/Library/Preferences/other.plist", f));
        assert!(!enabled("/Users/x/Documents", f));
    }
}
