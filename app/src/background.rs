//! What Managr does whatever surfaces are open (the rail, or none): the
//! menu bar item and its commands, what mods ask for (Preferences, a tile,
//! quitting), hiding the Dock, and signals settling when their app comes to
//! the front.

use std::time::Duration;

use gpui::App;

use crate::{menubar, mods, pin, prefs, settings, tile};

/// How often the quick chores run (mods' requests), and how many of those
/// make a second (the rest).
const TICK: Duration = Duration::from_millis(250);
const SECOND: u32 = 4;

/// Opens Preferences (its own process), or brings it forward.
pub fn open_preferences() {
    prefs::show();
}

/// What the chores last saw, to act only on changes.
#[derive(Default)]
struct Seen {
    front: Option<String>,
    dock: Option<bool>,
}

/// Starts it all, once, at launch.
pub fn start(cx: &mut App) {
    // `managr shot`: pictures of Managr's windows, asked for over the bus.
    crate::shot::serve(cx);
    // Managr's permissions as they are at its start, for Preferences.
    std::thread::spawn(|| crate::permissions::publish(true));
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
                    // Embedded mods switched off since they loaded go.
                    crate::embed::sweep();
                    // Which mods each host holds, for Preferences › Mods.
                    crate::embed::publish_hosted();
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
        menubar::Command::OpenTile(name) => tile::open(&name),
        menubar::Command::Quit => quit(cx),
    }
}

/// Quits, the Dock back as you had it first (if the rail hid it).
fn quit(cx: &mut App) {
    crate::dock_hide::restore_for_quit();
    cx.quit();
}

/// What mods asked Managr to do.
fn requests(cx: &mut App) {
    for request in mods::take_requests() {
        match request {
            mods::Request::Preferences(None) => open_preferences(),
            mods::Request::Preferences(Some(page)) => prefs::show_page(&page),
            mods::Request::OpenTile(name) => tile::open(&name),
            mods::Request::Quit => quit(cx),
            mods::Request::Setup(step) => crate::setup::open(step, cx),
        }
    }
}

fn each_second(seen: &mut Seen) {
    // Managr's permissions, for Preferences (its own app has its own),
    // while it's open.
    if pin::is_running(&tile::bundle_id(mods::PREFERENCES)) {
        std::thread::spawn(|| crate::permissions::publish(false));
    }
    // The Dock hidden while the rail shows (`hide_dock`), off the UI
    // thread: it reads and writes the Dock's settings and restarts it.
    let hide = crate::dock_hide::wanted();
    if seen.dock != Some(hide) {
        seen.dock = Some(hide);
        std::thread::spawn(move || crate::dock_hide::apply(hide));
    }
    // An app came to the front: its finished signals are seen.
    let front = pin::frontmost_bundle();
    if front != seen.front {
        if let Some(app) = &front {
            crate::bus::settle(app);
        }
        seen.front = front.clone();
    }
    // What the menu bar item shows next time it opens.
    menubar::update(menubar::Snapshot {
        rail_shown: !settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false),
        tiles: mods::launchable().into_iter().filter(|(n, _)| mods::is_enabled(n)).collect(),
    });
}
