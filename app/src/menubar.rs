//! Managr in the menu bar: a way in that doesn't depend on the rail.
//! Preferences…, Show/Hide Rail, the mods that open as tiles (Open Desk),
//! the spaces, Quit.
//!
//! AppKit sends menu clicks to an Objective-C object; this one forwards them
//! over a channel to `background`, which carries them out (Show/Hide Rail
//! flips the rail mod's `hidden` setting). The menu is rebuilt each time it
//! opens, from a snapshot `background` refreshes every second.

use std::sync::{Mutex, OnceLock};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};

/// What a menu item asks Managr to do.
#[derive(Clone, Debug)]
pub enum Command {
    Preferences,
    ToggleRail,
    SwitchSpace(usize),
    /// Opens a mod as a tile (its folder name).
    OpenTile(String),
    Quit,
}

/// What the menu shows, refreshed every second by `background`.
#[derive(Clone, Default)]
pub struct Snapshot {
    /// Each space's name, and whether it's the one shown; none without a
    /// spaces provider.
    pub spaces: Vec<(String, bool)>,
    /// Whether the rail's `hidden` setting is off.
    pub rail_shown: bool,
    /// Mods that open as tiles: name and title.
    pub tiles: Vec<(String, String)>,
}

fn snapshot() -> &'static Mutex<Snapshot> {
    static S: OnceLock<Mutex<Snapshot>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Updates what the menu will show the next time it opens.
pub fn update(s: Snapshot) {
    *snapshot().lock().unwrap() = s;
}

fn sender() -> &'static OnceLock<async_channel::Sender<Command>> {
    static TX: OnceLock<async_channel::Sender<Command>> = OnceLock::new();
    &TX
}

// Item tags: what each item does.
const TAG_PREFERENCES: isize = 1;
const TAG_TOGGLE_RAIL: isize = 2;
const TAG_QUIT: isize = 3;
const TAG_SPACE: isize = 100;
const TAG_TILE: isize = 200;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ManagrMenuTarget"]
    struct Target;

    impl Target {
        #[unsafe(method(pick:))]
        fn pick(&self, item: *mut AnyObject) {
            let tag: isize = unsafe { msg_send![item, tag] };
            let command = match tag {
                TAG_PREFERENCES => Command::Preferences,
                TAG_TOGGLE_RAIL => Command::ToggleRail,
                TAG_QUIT => Command::Quit,
                t if t >= TAG_TILE => {
                    let tiles = snapshot().lock().unwrap().tiles.clone();
                    match tiles.get((t - TAG_TILE) as usize) {
                        Some((name, _)) => Command::OpenTile(name.clone()),
                        None => return,
                    }
                }
                t if t >= TAG_SPACE => Command::SwitchSpace((t - TAG_SPACE) as usize),
                _ => return,
            };
            if let Some(tx) = sender().get() {
                let _ = tx.try_send(command);
            }
        }

        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: *mut AnyObject) {
            let s = snapshot().lock().unwrap().clone();
            unsafe {
                let _: () = msg_send![menu, removeAllItems];
                add(menu, self, "Preferences…", TAG_PREFERENCES, ",", false);
                add(menu, self, if s.rail_shown { "Hide Rail" } else { "Show Rail" }, TAG_TOGGLE_RAIL, "", false);
                separator(menu);
                if !s.tiles.is_empty() {
                    for (i, (_, title)) in s.tiles.iter().enumerate() {
                        add(menu, self, &format!("Open {title}"), TAG_TILE + i as isize, "", false);
                    }
                    separator(menu);
                }
                // Spaces only while a spaces provider is on.
                if !s.spaces.is_empty() {
                    for (i, (name, current)) in s.spaces.iter().enumerate() {
                        add(menu, self, name, TAG_SPACE + i as isize, "", *current);
                    }
                    separator(menu);
                }
                add(menu, self, "Quit Managr", TAG_QUIT, "q", false);
            }
        }
    }
);

unsafe fn add(menu: *mut AnyObject, target: &Target, title: &str, tag: isize, key: &str, checked: bool) {
    let title = objc2_foundation::NSString::from_str(title);
    let key = objc2_foundation::NSString::from_str(key);
    let action: Sel = sel!(pick:);
    unsafe {
        let item: *mut AnyObject = msg_send![objc2::class!(NSMenuItem), alloc];
        let item: *mut AnyObject = msg_send![item, initWithTitle: &*title, action: action, keyEquivalent: &*key];
        let _: () = msg_send![item, setTarget: target];
        let _: () = msg_send![item, setTag: tag];
        // NSControlStateValueOn = 1.
        let _: () = msg_send![item, setState: if checked { 1isize } else { 0isize }];
        let _: () = msg_send![menu, addItem: item];
        let _: () = msg_send![item, release];
    }
}

unsafe fn separator(menu: *mut AnyObject) {
    unsafe {
        let item: *mut AnyObject = msg_send![objc2::class!(NSMenuItem), separatorItem];
        let _: () = msg_send![menu, addItem: item];
    }
}

/// Puts Managr in the menu bar. Commands arrive on the returned channel.
/// Call once, on the main thread.
pub fn install() -> Option<async_channel::Receiver<Command>> {
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("managr: menu bar item: not on the main thread");
        return None;
    };
    let (tx, rx) = async_channel::unbounded();
    if sender().set(tx).is_err() {
        eprintln!("managr: menu bar item: already installed");
        return None;
    }
    unsafe {
        let target: Retained<Target> = {
            let this = Target::alloc(mtm).set_ivars(());
            msg_send![super(this), init]
        };
        let bar: *mut AnyObject = msg_send![objc2::class!(NSStatusBar), systemStatusBar];
        // NSVariableStatusItemLength = -1.
        let item: *mut AnyObject = msg_send![bar, statusItemWithLength: -1.0f64];
        if item.is_null() {
            eprintln!("managr: macOS refused the menu bar item");
            return None;
        }
        let _: *mut AnyObject = msg_send![item, retain];
        let button: *mut AnyObject = msg_send![item, button];
        // The app icon's dog as an outline, a template so macOS tints it;
        // Apple's sidebar symbol if the SVG won't load.
        let label = objc2_foundation::NSString::from_str("Managr");
        let image = icon();
        let image: *mut AnyObject = if image.is_null() {
            let name = objc2_foundation::NSString::from_str("sidebar.right");
            msg_send![objc2::class!(NSImage), imageWithSystemSymbolName: &*name, accessibilityDescription: &*label]
        } else {
            image
        };
        if !image.is_null() {
            let _: () = msg_send![image, setTemplate: true];
            let _: () = msg_send![image, setAccessibilityDescription: &*label];
            let _: () = msg_send![button, setImage: image];
        } else {
            let _: () = msg_send![button, setTitle: &*label];
        }
        let menu: *mut AnyObject = msg_send![objc2::class!(NSMenu), alloc];
        let menu: *mut AnyObject = msg_send![menu, init];
        let _: () = msg_send![menu, setDelegate: &*target];
        let _: () = msg_send![item, setMenu: menu];
        // Both live as long as the app.
        std::mem::forget(target);
    }
    Some(rx)
}

/// The menu bar icon (assets/menubar-icon.svg), 18 pt; null if it won't load.
unsafe fn icon() -> *mut AnyObject {
    const SVG: &[u8] = include_bytes!("../assets/menubar-icon.svg");
    unsafe {
        let data: *mut AnyObject = msg_send![objc2::class!(NSData), dataWithBytes: SVG.as_ptr() as *const std::ffi::c_void, length: SVG.len()];
        let image: *mut AnyObject = msg_send![objc2::class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: data];
        if !image.is_null() {
            let _: () = msg_send![image, setSize: objc2_foundation::NSSize::new(18.0, 18.0)];
        }
        image
    }
}
