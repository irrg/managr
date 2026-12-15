//! Items: everything Managr shows (apps, windows, tabs, spaces, agents,
//! commands) as one kind of thing, with one set of actions. Places (the rail,
//! popovers, a launcher, tiles) draw items; they don't each invent their own.
//!
//! Actions are plain data ([`Do`]) so building items can be tested without a
//! UI, and every place runs them the same way.

use rift_client::{WindowId, WorkspaceData};

use crate::agents::{Activity, Agent};
use crate::spaces::Space;
use crate::tabs::Tab;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Window,
    Tab,
    Agent,
    Command,
    /// Something sent to the bus that wants you.
    Signal,
}

/// How an item's state reads at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Needs you (blocked, errored).
    High,
    /// Busy.
    Normal,
    /// Finished, settled.
    Plain,
    /// Idle.
    Dim,
}

/// What an item draws at icon size.
#[derive(Clone, Debug, PartialEq)]
pub enum Glyph {
    /// A Lucide icon.
    Icon(&'static str),
    /// A Lucide icon on a tile, with a small state badge on its corner.
    Badged { icon: &'static str, badge: &'static str, tone: Tone },
}

/// What running an action does.
/// The rail's width: narrow (icons) or wide (names beside them).
/// The screen edge the rail sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

/// Where along its edge the rail sits, when it's shorter than the edge:
/// the top (or left) end, the middle, or the bottom (or right) end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailWidth {
    Narrow,
    Wide,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Bring a window forward, switching to its space first when given.
    FocusWindow { space: Option<usize>, window: WindowId, server_id: Option<u32> },
    SwitchSpace(usize),
    /// Move a window into a space and bring it forward (a pinned app clicked
    /// in a space where it has no window: it comes here, not you there).
    BringWindow { window: WindowId, server_id: u32, to: usize },
    FocusTab { bundle: String, tab: TabRef },
    /// Show a herdr terminal.
    FocusPane(String),
    /// Bring an app forward, launching it if needed; one with no windows
    /// opens one (as the Dock does).
    OpenApp(String),
    /// Keep an app in the rail (name, bundle id), or stop keeping it.
    Pin { name: String, bundle: String },
    Unpin(String),
    /// Shows an app on every space (on) or not: a pinned app moves between
    /// all spaces and the current one, an unpinned one in or out of
    /// `all_spaces`.
    AllSpaces { name: String, bundle: String, on: bool },
    /// Dragged off the rail: neither pinned to all spaces nor shown on them.
    Forget(String),
    HideApp(String),
    QuitApp(String),
    /// Show the app's bundle in Finder.
    RevealApp(String),
    /// The rail's length along its edge, in points; None fills the edge.
    SetLength(Option<f32>),
    /// The rail's icon size, in points.
    SetIconSize(f32),
    /// Opens a plugin as a tile among the windows of this space.
    OpenTile(String),
    /// Closes a tile (its process).
    CloseTile(i32),
    /// Opens the Preferences window.
    OpenPreferences,
    /// Shows or hides the rail (Managr stays reachable from the menu bar).
    ToggleRail,
    /// Sets the rail's width: narrow (icons) or wide (names beside them).
    SetRailWidth(RailWidth),
    /// An app whose windows always open in a space (or no longer).
    AssignApp { space: usize, bundle: String },
    UnassignApp { space: usize, bundle: String },
    /// Moves windows (window-server ids) to a space, staying where you are.
    MoveWindows { windows: Vec<u32>, to: usize },
    /// Runs a signal's first action (opens its URL, brings its app forward…).
    Signal { source: String, id: String },
    /// Hides a signal until it's sent again.
    DismissSignal { source: String, id: String },
}

/// A tab, as an action needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct TabRef {
    pub window: usize,
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub label: &'static str,
    pub run: Do,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Unique among the items shown together.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub subtitle: Option<String>,
    pub glyph: Glyph,
    /// The one in front, open or active right now.
    pub current: bool,
    /// An on/off item (a setting) shows a switch in this state.
    pub switch: Option<bool>,
    /// The first is the main action: a click, or Return in a launcher.
    pub actions: Vec<Action>,
}

impl Item {
    pub fn main_action(&self) -> Option<&Do> {
        self.actions.first().map(|a| &a.run)
    }
}

/// Signals (from the bus) as items: their title and detail, an icon for
/// their kind, opening as their main action and Dismiss beside it.
pub fn signals(list: &[serde_json::Value]) -> Vec<Item> {
    list.iter()
        .filter_map(|s| {
            let text = |k: &str| s.get(k).and_then(serde_json::Value::as_str).map(str::to_owned);
            let (source, id) = (text("source")?, text("id")?);
            let icon = match (text("kind").as_deref(), text("urgency").as_deref()) {
                (Some("question"), _) => "message-circle-question",
                (Some("finished"), _) => "circle-check",
                (_, Some("high")) => "circle-alert",
                _ => "bell",
            };
            // Open first, always: with nothing to run it does nothing, and a
            // click on the row never dismisses.
            let actions = vec![
                Action { label: "Open", run: Do::Signal { source: source.clone(), id: id.clone() } },
                Action { label: "Dismiss", run: Do::DismissSignal { source: source.clone(), id: id.clone() } },
            ];
            Some(Item {
                id: format!("signal-{source}-{id}"),
                kind: Kind::Signal,
                title: text("title").unwrap_or_default(),
                subtitle: text("detail"),
                glyph: Glyph::Icon(icon),
                current: false,
                switch: None,
                actions,
            })
        })
        .collect()
}

/// A browser's tabs.
pub fn tabs(bundle: &str, list: &[Tab]) -> Vec<Item> {
    list.iter()
        .map(|t| Item {
            id: format!("tab-{}-{}", t.window, t.index),
            kind: Kind::Tab,
            title: untitled(&t.title),
            subtitle: host(&t.url),
            glyph: Glyph::Icon("globe"),
            current: t.active,
            switch: None,
            actions: vec![Action {
                label: "Show tab",
                run: Do::FocusTab { bundle: bundle.to_string(), tab: TabRef { window: t.window, index: t.index } },
            }],
        })
        .collect()
}

/// An app's windows in every space. `front` is the window server id of the
/// app's front window, which wins over Rift's focus flag when known.
pub fn windows(app: &str, workspaces: &[WorkspaceData], spaces: &[Space], front: Option<u32>) -> Vec<Item> {
    workspaces
        .iter()
        .flat_map(|w| w.windows.iter().map(move |x| (w, x)))
        .filter(|(_, x)| x.app_name.as_deref() == Some(app))
        .map(|(w, x)| {
            let space_name = spaces.get(w.index).map(|s| s.name.clone()).unwrap_or_else(|| w.name.clone());
            let current = match (front, x.window_server_id) {
                (Some(f), Some(id)) => f == id,
                _ => x.is_focused,
            };
            Item {
                id: format!("win-{}-{}", x.id.pid, x.id.idx),
                kind: Kind::Window,
                title: untitled(&x.title),
                // Other spaces are named; the current one goes without saying.
                subtitle: (!w.is_active).then_some(space_name),
                glyph: Glyph::Icon("app-window"),
                current,
                switch: None,
                actions: vec![Action {
                    label: "Show window",
                    run: Do::FocusWindow {
                        space: (!w.is_active).then_some(w.index),
                        window: x.id,
                        server_id: x.window_server_id,
                    },
                }],
            }
        })
        .collect()
}

/// What clicking an app's icon does: show its window in the current space.
pub fn open_app(app: &str, workspaces: &[WorkspaceData]) -> Option<Do> {
    let active = workspaces.iter().find(|w| w.is_active)?;
    let win = active.windows.iter().find(|x| x.app_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(app)))?;
    Some(Do::FocusWindow { space: None, window: win.id, server_id: win.window_server_id })
}

/// herdr's agents, most urgent first (the order [`crate::agents`] keeps).
pub fn agents(list: &[Agent]) -> Vec<Item> {
    list.iter()
        .map(|a| {
            if !a.is_agent {
                let sub = [a.place.clone(), a.folder.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                return Item {
                    id: format!("terminal-{}", a.terminal),
                    kind: Kind::Agent,
                    title: a.name.clone(),
                    subtitle: Some(sub).filter(|s| !s.is_empty()),
                    glyph: Glyph::Icon("terminal"),
                    current: false,
                    switch: None,
                    actions: vec![Action { label: "Show terminal", run: Do::FocusPane(a.terminal.clone()) }],
                };
            }
            let (badge, tone) = match a.activity {
                Activity::Blocked => ("circle-alert", Tone::High),
                Activity::Error => ("circle-x", Tone::High),
                Activity::Working => ("loader", Tone::Normal),
                Activity::Done => ("circle-check", Tone::Plain),
                Activity::Idle => ("circle-pause", Tone::Dim),
            };
            let sub = [Some(a.detail.clone()).filter(|d| !d.is_empty()), a.folder.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            Item {
                id: format!("agent-{}", a.terminal),
                kind: Kind::Agent,
                title: a.name.clone(),
                subtitle: Some(sub).filter(|s| !s.is_empty()),
                glyph: Glyph::Badged { icon: "bot", badge, tone },
                current: false,
                switch: None,
                actions: vec![Action { label: "Show agent", run: Do::FocusPane(a.terminal.clone()) }],
            }
        })
        .collect()
}

/// A tile's right-click menu.
pub fn tile_menu(pid: i32) -> Vec<Item> {
    vec![Item {
        id: "tile-close".into(),
        kind: Kind::Command,
        title: "Close".into(),
        subtitle: None,
        glyph: Glyph::Icon("x"),
        current: false,
        switch: None,
        actions: vec![Action { label: "Close", run: Do::CloseTile(pid) }],
    }]
}

/// An app's right-click menu, Dock-style: its windows, then what you can do
/// with the app itself.
/// Where an app's windows here can go: the other spaces (index, name), and
/// those windows (window-server ids).
#[derive(Default)]
pub struct Moves {
    pub spaces: Vec<(usize, String)>,
    pub windows: Vec<u32>,
    /// Every space (index, name), for "Always Open in", and the one the app
    /// is assigned to.
    pub all: Vec<(usize, String)>,
    pub assigned: Option<usize>,
}

pub fn app_menu(name: &str, bundle: &str, windows: Vec<Item>, pinned: bool, everywhere: bool, running: bool, tile: Option<String>, moves: Moves) -> Vec<Item> {
    let command = |id: &str, title: &str, icon: &'static str, label: &'static str, run: Do| Item {
        id: format!("menu-{id}"),
        kind: Kind::Command,
        title: title.to_string(),
        subtitle: None,
        glyph: Glyph::Icon(icon),
        current: false,
        switch: None,
        actions: vec![Action { label, run }],
    };
    let mut out = windows;
    if !running {
        out.push(command("open", &format!("Open {name}"), "play", "Open", Do::OpenApp(bundle.into())));
    }
    // Pinned: the icon stays when it quits (on all spaces, or on the space
    // it's pinned to). On all spaces: shown on every space.
    out.push(if pinned {
        command("unpin", "Unpin Application", "pin-off", "Unpin", Do::Unpin(bundle.into()))
    } else {
        command("pin", "Pin Application", "pin", "Pin", Do::Pin { name: name.into(), bundle: bundle.into() })
    });
    out.push(Item {
        id: "menu-all-spaces".into(),
        kind: Kind::Command,
        title: "Show on All Spaces".into(),
        subtitle: None,
        glyph: Glyph::Icon(if everywhere { "check" } else { "layers" }),
        current: everywhere,
        switch: None,
        actions: vec![Action {
            label: if everywhere { "Stop" } else { "Show" },
            run: Do::AllSpaces { name: name.into(), bundle: bundle.into(), on: !everywhere },
        }],
    });
    // A plugin of its own (Music, Calendar): it can sit among the windows.
    if let Some(plugin) = tile {
        out.push(command("tile", "Show as Tile", "app-window", "Show", Do::OpenTile(plugin)));
    }
    // Its windows in this space, to another space.
    if !moves.windows.is_empty() {
        for (index, space) in moves.spaces {
            out.push(command(
                &format!("move-{index}"),
                &format!("Move to {space}"),
                "arrow-right-left",
                "Move",
                Do::MoveWindows { windows: moves.windows.clone(), to: index },
            ));
        }
    }
    // Always Open in: where its new windows go, however it's launched.
    // Checked where it's assigned; choosing that one unassigns it.
    for (index, space) in &moves.all {
        let on = moves.assigned == Some(*index);
        out.push(Item {
            id: format!("menu-always-{index}"),
            kind: Kind::Command,
            title: format!("Always Open in {space}"),
            subtitle: None,
            glyph: Glyph::Icon(if on { "check" } else { "map-pin" }),
            current: on,
            switch: None,
            actions: vec![Action {
                label: if on { "Stop" } else { "Always" },
                run: if on {
                    Do::UnassignApp { space: *index, bundle: bundle.into() }
                } else {
                    Do::AssignApp { space: *index, bundle: bundle.into() }
                },
            }],
        });
    }
    out.push(command("reveal", "Show in Finder", "folder-search", "Show", Do::RevealApp(bundle.into())));
    if running {
        out.push(command("hide", "Hide", "eye-off", "Hide", Do::HideApp(bundle.into())));
        out.push(command("quit", "Quit", "power", "Quit", Do::QuitApp(bundle.into())));
    }
    out
}

/// Running apps (name, bundle id) with no window in any space, in the order
/// given. The rail shows them after the current space's apps.
pub fn windowless(running: &[(String, String)], workspaces: &[WorkspaceData]) -> Vec<(String, String)> {
    let has_window = |name: &str, bundle: &str| {
        workspaces.iter().flat_map(|w| &w.windows).any(|x| {
            x.bundle_id.as_deref() == Some(bundle) || x.app_name.as_deref() == Some(name)
        })
    };
    running.iter().filter(|(name, bundle)| !has_window(name, bundle)).cloned().collect()
}

fn untitled(title: &str) -> String {
    if title.trim().is_empty() { "Untitled".into() } else { title.to_string() }
}

/// A URL's host without "www.".
fn host(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let host = rest.split('/').next()?.trim_start_matches("www.");
    (!host.is_empty()).then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_open_first_and_dismiss() {
        let list = vec![
            serde_json::json!({"source":"claude","id":"s1","kind":"question","title":"Allow Bash?","detail":"managr","actions":[{"type":"focus-app"}]}),
            serde_json::json!({"source":"test","id":"x","kind":"note","title":"No action"}),
        ];
        let items = signals(&list);
        assert_eq!(items[0].glyph, Glyph::Icon("message-circle-question"));
        assert_eq!(items[0].subtitle.as_deref(), Some("managr"));
        assert_eq!(items[0].main_action(), Some(&Do::Signal { source: "claude".into(), id: "s1".into() }));
        assert_eq!(items[0].actions[1].label, "Dismiss");
        // Nothing to run: Open is still first, so a click never dismisses.
        assert_eq!(items[1].actions[0].label, "Open");
        assert_eq!(items[1].glyph, Glyph::Icon("bell"));
    }
    use serde_json::json;

    fn workspaces() -> Vec<WorkspaceData> {
        let win = |idx: u32, app: &str, title: &str, focused: bool| {
            json!({
                "id": {"pid": 10, "idx": idx}, "title": title,
                "frame": {"origin": {"x": 0, "y": 0}, "size": {"width": 1, "height": 1}},
                "is_floating": false, "is_focused": focused, "bundle_id": null,
                "app_name": app, "window_server_id": idx + 100, "layout_position": null
            })
        };
        serde_json::from_value(json!([
            {"id": "a", "index": 0, "name": "One", "layout_mode": "tiling", "is_active": true, "window_count": 2,
             "windows": [win(1, "Finder", "irrg", true), win(2, "Finder", "", false)]},
            {"id": "b", "index": 1, "name": "Two", "layout_mode": "tiling", "is_active": false, "window_count": 2,
             "windows": [win(3, "Finder", "config", false), win(4, "Safari", "news", false)]}
        ]))
        .expect("workspace fixture")
    }

    fn spaces() -> Vec<Space> {
        vec![Space { name: "Home".into(), icon: "house".into(), apps: vec![] }, Space { name: "Code".into(), icon: "code".into(), apps: vec![] }]
    }

    #[test]
    fn windows_name_other_spaces_and_switch_to_them() {
        let items = windows("Finder", &workspaces(), &spaces(), None);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].subtitle, None);
        assert_eq!(items[1].title, "Untitled");
        assert_eq!(items[2].subtitle.as_deref(), Some("Code"));
        assert!(matches!(items[0].main_action(), Some(Do::FocusWindow { space: None, .. })));
        assert!(matches!(items[2].main_action(), Some(Do::FocusWindow { space: Some(1), .. })));
    }

    #[test]
    fn front_window_wins_over_rift_focus() {
        let rift = windows("Finder", &workspaces(), &spaces(), None);
        assert!(rift[0].current && !rift[1].current);
        let front = windows("Finder", &workspaces(), &spaces(), Some(102));
        assert!(!front[0].current && front[1].current);
    }

    #[test]
    fn open_app_only_looks_in_the_current_space() {
        assert!(matches!(open_app("finder", &workspaces()), Some(Do::FocusWindow { space: None, .. })));
        assert_eq!(open_app("Safari", &workspaces()), None);
    }

    #[test]
    fn tabs_show_hosts() {
        let list = vec![
            Tab { window: 0, index: 0, title: "News".into(), url: "https://www.example.com/a".into(), active: false },
            Tab { window: 0, index: 1, title: "".into(), url: "about:blank".into(), active: true },
        ];
        let items = tabs("com.apple.Safari", &list);
        assert_eq!(items[0].subtitle.as_deref(), Some("example.com"));
        assert_eq!(items[1].title, "Untitled");
        assert_eq!(items[1].subtitle, None);
        assert!(items[1].current);
        assert_eq!(
            items[1].main_action(),
            Some(&Do::FocusTab { bundle: "com.apple.Safari".into(), tab: TabRef { window: 0, index: 1 } })
        );
    }

    #[test]
    fn agents_carry_state_and_folder() {
        let a = Agent {
            terminal: "w1:p2".into(),
            name: "Claude".into(),
            detail: "Allow edit?".into(),
            folder: Some("managr".into()),
            activity: Activity::Blocked,
            is_agent: true,
            place: None,
        };
        let items = agents(&[a]);
        assert_eq!(items[0].subtitle.as_deref(), Some("Allow edit? · managr"));
        assert_eq!(items[0].glyph, Glyph::Badged { icon: "bot", badge: "circle-alert", tone: Tone::High });
        assert_eq!(items[0].main_action(), Some(&Do::FocusPane("w1:p2".into())));
    }

    #[test]
    fn windowless_apps_are_the_ones_without_windows() {
        let running = vec![
            ("Finder".to_string(), "com.apple.finder".to_string()),
            ("Music".to_string(), "com.apple.Music".to_string()),
            ("Safari".to_string(), "com.apple.Safari".to_string()),
        ];
        let left = windowless(&running, &workspaces());
        assert_eq!(left, vec![("Music".to_string(), "com.apple.Music".to_string())]);
    }

    #[test]
    fn app_menu_follows_state() {
        let menu = |pinned, running| -> Vec<String> {
            app_menu("Music", "com.apple.Music", Vec::new(), pinned, pinned, running, None, Moves::default()).into_iter().map(|i| i.title).collect()
        };
        assert_eq!(menu(true, true), ["Unpin Application", "Show on All Spaces", "Show in Finder", "Hide", "Quit"]);
        assert_eq!(menu(false, false), ["Open Music", "Pin Application", "Show on All Spaces", "Show in Finder"]);
        let with_windows = app_menu("Finder", "com.apple.finder", windows("Finder", &workspaces(), &spaces(), None), false, false, true, None, Moves::default());
        assert_eq!(with_windows[0].kind, Kind::Window);
        // Windows here can move to the other spaces.
        let moves = Moves { spaces: vec![(1, "Code".into())], windows: vec![42], ..Default::default() };
        let menu = app_menu("Finder", "com.apple.finder", Vec::new(), false, false, true, None, moves);
        let mv = menu.iter().find(|i| i.title == "Move to Code").unwrap();
        assert_eq!(mv.main_action(), Some(&Do::MoveWindows { windows: vec![42], to: 1 }));
        // Always Open in: checked where assigned, and choosing it unassigns.
        let moves = Moves { all: vec![(0, "Home".into()), (1, "Code".into())], assigned: Some(1), ..Default::default() };
        let menu = app_menu("Music", "com.apple.Music", Vec::new(), false, false, true, None, moves);
        let home = menu.iter().find(|i| i.title == "Always Open in Home").unwrap();
        let code = menu.iter().find(|i| i.title == "Always Open in Code").unwrap();
        assert!(!home.current && code.current);
        assert_eq!(code.main_action(), Some(&Do::UnassignApp { space: 1, bundle: "com.apple.Music".into() }));
        assert_eq!(home.main_action(), Some(&Do::AssignApp { space: 0, bundle: "com.apple.Music".into() }));
    }

}
