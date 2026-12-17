//! What Managr does whatever surfaces are open (the rail, or none): the
//! menu bar item and its commands, what mods ask for (Preferences, a tile,
//! quitting), the window engine's facts (which spaces are managed, the
//! latest spaces and windows, where apps were last used), signals settling
//! when their app comes to the front, and the spaces copied into Rift's
//! config when they change.

use std::time::Duration;

use gpui::App;

use crate::{last_space, menubar, menubar_hide, mods, pin, prefs, settings, spaces, tile, wm};

/// How often the quick chores run (mods' requests), and how many of those
/// make a second (the rest).
const TICK: Duration = Duration::from_millis(250);
const SECOND: u32 = 4;

/// Why the window engine isn't answering, while it isn't.
static STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The window engine's trouble, if any ("waiting for the window engine").
pub fn wm_status() -> Option<String> {
    STATUS.lock().unwrap().clone()
}

/// Opens Preferences (its own process), or brings it forward.
pub fn open_preferences() {
    prefs::show();
}

/// What the chores last saw, to act only on changes.
#[derive(Default)]
struct Seen {
    front: Option<String>,
    windows: Option<serde_json::Value>,
    spaces: Option<Vec<spaces::Space>>,
    dock: Option<bool>,
    menubar: Option<(menubar_hide::Mode, Vec<String>)>,
    menubar_at: Option<std::time::Instant>,
}

/// Starts it all, once, at launch.
pub fn start(wm_running: bool, cx: &mut App) {
    // Managr's permissions as they are at its start, for Preferences.
    std::thread::spawn(|| crate::permissions::publish(true));
    if wm_running {
        // Whether spaces are managed now (⌥Z), and the latest spaces and
        // windows for whoever asks (wm::latest), whatever draws them.
        wm::remember_managed();
        let rx = wm::watch();
        std::thread::spawn(move || {
            while let Ok(update) = rx.recv_blocking() {
                *STATUS.lock().unwrap() = update.err();
            }
        });
    }
    // The menu bar item, made once launch has finished: made earlier, macOS
    // never lays it out (it stays 0 points tall).
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(800)).await;
        let Some(menu_rx) = cx.update(|_| menubar::install()) else { return };
        while let Ok(command) = menu_rx.recv().await {
            cx.update(|cx| run(command, cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut seen = Seen::default();
        let mut n: u32 = 0;
        loop {
            cx.background_executor().timer(TICK).await;
            n = n.wrapping_add(1);
            cx.update(|cx| {
                requests(cx);
                if n % SECOND == 0 {
                    each_second(&mut seen);
                }
            });
        }
    })
    .detach();
}

/// A menu bar command.
fn run(command: menubar::Command, cx: &mut App) {
    match command {
        menubar::Command::Preferences => open_preferences(),
        // Flips the rail's `hidden` setting; the rail mod follows it.
        menubar::Command::ToggleRail => {
            let hidden = settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false);
            settings::set("rail", "hidden", serde_json::Value::from(!hidden));
        }
        menubar::Command::SwitchSpace(index) => {
            wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)))
        }
        menubar::Command::OpenTile(name) => tile::open(&name),
        menubar::Command::Quit => quit(cx),
    }
}

/// Quits, the Dock back as you had it first (if the rail hid it).
fn quit(cx: &mut App) {
    crate::dock_hide::restore_for_quit();
    crate::menubar_hide::restore_for_quit();
    cx.quit();
}

/// What mods asked Managr to do.
fn requests(cx: &mut App) {
    // Preferences asked for the menu bar file's Open panel (modal, here
    // on the main thread).
    if crate::menubar_access::take_ask() {
        crate::menubar_access::show_panel();
    }
    for request in mods::take_requests() {
        match request {
            mods::Request::Preferences => open_preferences(),
            mods::Request::OpenTile(name) => tile::open(&name),
            mods::Request::Quit => quit(cx),
        }
    }
}

fn each_second(seen: &mut Seen) {
    // Managr's permissions, for Preferences (its own app has its own),
    // while it's open.
    if pin::is_running(&format!("dev.irrg.managr.tile.{}", mods::PREFERENCES)) {
        std::thread::spawn(|| crate::permissions::publish(false));
    }
    // The Dock hidden while the rail shows (`hide_dock`), off the UI
    // thread: it reads and writes the Dock's settings and restarts it.
    let hide = crate::dock_hide::wanted();
    if seen.dock != Some(hide) {
        seen.dock = Some(hide);
        std::thread::spawn(move || crate::dock_hide::apply(hide));
    }
    // Menu bar items hidden while the band is in the rail
    // (`hide_in_menu_bar`): on a change, and every 30 s while on (for
    // apps that appeared since) or while a restore is still owed. Busy
    // with the last one: tried again next second.
    let want = menubar_hide::wanted_now();
    if (seen.menubar.as_ref() != Some(&want) || menubar_hide::due(want.0, seen.menubar_at)) && menubar_hide::start(want.0, want.1.clone()) {
        seen.menubar = Some(want);
        seen.menubar_at = Some(std::time::Instant::now());
    }
    // An app came to the front: its finished signals are seen.
    let front = pin::frontmost_bundle();
    if front != seen.front {
        if let Some(app) = &front {
            crate::bus::settle(app);
        }
        seen.front = front.clone();
    }
    // Where apps were last used: their windows, and the app in front.
    let workspaces = wm::latest().unwrap_or_default();
    let windows = serde_json::to_value(&workspaces).ok();
    if windows != seen.windows {
        last_space::with(|l| l.observe(&workspaces, front.as_deref()));
        seen.windows = windows;
    }
    // Your spaces changed (in settings.json): Rift's copy follows.
    let list = spaces::load();
    if seen.spaces.as_ref() != Some(&list) {
        if seen.spaces.is_some()
            && let Err(e) = spaces::sync_rift_config(&list)
        {
            eprintln!("managr: cannot update Rift's config: {e}");
        }
        seen.spaces = Some(list.clone());
    }
    // What the menu bar item shows next time it opens.
    let active = workspaces.iter().find(|w| w.is_active).map(|w| w.index);
    menubar::update(menubar::Snapshot {
        spaces: list.iter().enumerate().map(|(i, s)| (s.name.clone(), Some(i) == active)).collect(),
        rail_shown: !settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false),
        tiles: mods::launchable().into_iter().filter(|(n, _)| mods::is_enabled(n)).collect(),
    });
}
