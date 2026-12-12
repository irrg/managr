//! sidestep: a rail pinned to the left edge of the screen: workspaces, the
//! current workspace's apps and signals (docs/signal-format.md) as icons.
//! Hovering an icon opens a popover with its name and what's inside it;
//! pinned, the rail widens to show labels.

mod agents;
mod assets;
mod calendar;
mod capture;
mod core;
mod herdr_compat;
mod icons;
mod items;
mod last_space;
mod look;
mod order;
mod palette;
use palette::p;
mod permissions;
mod prefs;
mod pin;
mod pinned;
mod signals;
mod spaces;
mod swipe;
mod tile;
mod state;
mod settings;
mod tabs;
mod menubar;
mod mods;
mod wm;

use std::cell::Cell;
use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, FontWeight, Hsla, Pixels, SharedString, Window, WindowBounds, WindowKind, WindowOptions,
    div, px, rgb, size,
};
use rift_client::{ReactorCommand, RiftCommand, WorkspaceData};

use signals::Signal;

/// Collapsed width. Rift keeps windows this far from the left edge.
pub const RAIL: f32 = 56.;
const EXPANDED: f32 = 240.;
/// The wide rail: room for a widget's tile beside or instead of the icon.
const WIDE: f32 = 96.;
/// Transparent room past the open rail so its shadow isn't cut off.
const SHADOW_ROOM: f32 = 24.;
/// Popovers: widest size, and the gap between them and the rail.
const POPOVER: f32 = 300.;
/// Popovers sit just clear of the rail: overlapping translucent layers
/// would darken where they stack.
const POPOVER_GAP: f32 = 6.;
/// Tallest a popover gets; longer lists (a browser's tabs) scroll inside.
const POPOVER_MAX: f32 = 460.;
/// How long the pointer rests on an icon before its popover opens. Once one
/// is open, moving to another icon switches at once.
const HOVER_DELAY: Duration = Duration::from_millis(150);

/// What a popover shows.
#[derive(Clone, PartialEq)]
enum Pop {
    /// Sidestep's settings.
    Settings,
    /// Just a name (and a hint, like a shortcut).
    Tag { key: String, title: String, hint: Option<String> },
    Herdr,
    /// An app's windows, or a browser's tabs.
    App { name: String, bundle: Option<String> },
    /// An app's right-click menu.
    Menu { name: String, bundle: String, pinned: bool, running: bool },
    /// A tile's right-click menu.
    TileMenu { title: String, pid: i32 },
    #[allow(dead_code)] // hidden for now; signals will show with their apps
    Signals,
}

/// Whether Herdr's popover is open: herdr's picture is polled only then.
static HERDR_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An app in the rail.
struct AppEntry {
    name: String,
    bundle: Option<String>,
    /// A window of it in the current space.
    here: Option<rift_client::WindowData>,
    /// Else one in another space (its index).
    elsewhere: Option<(usize, rift_client::WindowData)>,
    running: bool,
    pinned: bool,
    /// Its place among the pinned apps.
    slot: Option<usize>,
}

/// Which edge the rail is on (`rail_side` in state.json): right unless set
/// otherwise, a nod to LiteStep.
fn saved_side() -> items::Side {
    match settings::get("rail", "side").and_then(|v| v.as_str().map(String::from)).as_deref() {
        Some("left") => items::Side::Left,
        Some("bottom") => items::Side::Bottom,
        _ => items::Side::Right,
    }
}

/// Where along its edge the rail sits (`rail_anchor`): the middle unless set.
fn saved_anchor() -> items::Anchor {
    match settings::get("rail", "anchor").and_then(|v| v.as_str().map(String::from)).as_deref() {
        Some("start") => items::Anchor::Start,
        Some("end") => items::Anchor::End,
        _ => items::Anchor::Center,
    }
}

/// The rail's length along its edge (`rail_length`); none fills the edge.
fn saved_length() -> Option<f32> {
    settings::get("rail", "length").and_then(|v| v.as_f64()).map(|v| v as f32)
}

/// Whether the rail is switched off (`hidden`).
fn saved_hidden() -> bool {
    settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Space around the rail (`rail_margin`), 5 points unless set.
fn saved_margin() -> f32 {
    settings::get("rail", "margin").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(5.)
}

/// Rift's outer gaps: room for the rail and the space around it, on its
/// edge; none when it's hidden.
fn rail_gaps(side: items::Side, labels: bool, margin: f32, hidden: bool) {
    if hidden {
        spaces::set_rail_gap(0, 0, 0);
        return;
    }
    let across = (rail_width(labels && side != items::Side::Bottom, false) + 2. * margin) as u32;
    match side {
        items::Side::Left => spaces::set_rail_gap(across, 0, 0),
        items::Side::Right => spaces::set_rail_gap(0, across, 0),
        items::Side::Bottom => spaces::set_rail_gap(0, 0, (RAIL + 2. * margin) as u32),
    }
}

/// The shortest the rail can be dragged.
const MIN_LENGTH: f32 = 160.;

/// The rail window on a side: the widest rail, a popover beside it, room
/// for shadows and the most space around it.
const SIDE_WINDOW: f32 = EXPANDED + POPOVER_GAP + POPOVER + SHADOW_ROOM + 16.;
/// The rail window on the bottom: the rail, a popover above it, and room.
const BOTTOM_WINDOW: f32 = RAIL + POPOVER_GAP + POPOVER_MAX + SHADOW_ROOM + 16.;

/// Resizing one of the rail's scrolling sections by the divider after the
/// pinned apps (`pinned`) or the one before the spaces.
struct ResizeSection {
    pinned: bool,
}

impl Render for ResizeSection {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A section's saved size along the rail (`pinned_size`, `spaces_size`);
/// none fits its contents.
fn saved_size(key: &str) -> Option<f32> {
    settings::get("rail", key).and_then(|v| v.as_f64()).map(|v| v as f32)
}

/// Resizing the rail's length: dragging its start end (top or left) or its
/// other end.
struct ResizeLength {
    end: bool,
}

impl Render for ResizeLength {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A row's place along the rail, for lining a popover up with it: its top
/// and height on a side, its left and width on the bottom.
fn along(bottom: bool, b: Bounds<Pixels>) -> (f32, f32) {
    if bottom {
        (b.origin.x.as_f32(), b.size.width.as_f32())
    } else {
        (b.origin.y.as_f32(), b.size.height.as_f32())
    }
}

/// The rail's two groups of apps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    Pinned,
    Space,
}

/// Space between a label (or its shortcut) and the rail's edge, clear of the
/// running triangles that sit on the screen-side edge.
const LABEL_MARGIN: f32 = 20.;

/// The wide rail's row of spaces: how many fit beside the gear, and the
/// distance from one tile to the next.
const SPACES_FIT: usize = 4;
const SPACE_PITCH: f32 = TILE + 2.;

/// The height of an app's row in the rail.
const ROW_H: f32 = TILE;

/// An entry in this space's group: an app, or one of Sidestep's tiles.
enum SpaceItem {
    App(AppEntry),
    Tile(rift_client::WindowData),
}

impl SpaceItem {
    /// Its key in the saved order: an app's bundle id, `tile:<plugin>`.
    fn key(&self) -> Option<String> {
        match self {
            SpaceItem::App(e) => e.bundle.clone(),
            SpaceItem::Tile(w) => Some(tile_key(&w.title)),
        }
    }
}

/// A tile's key in the saved order, from its window title.
fn tile_key(window_title: &str) -> String {
    let plugin = mods::by_tile_title(window_title).unwrap_or_else(|| window_title.trim_start_matches("Sidestep · ").to_lowercase());
    format!("tile:{plugin}")
}

/// The rail's inner edge being dragged, to switch width. Draws nothing as
/// it follows the pointer.
#[derive(Clone)]
struct ResizeRail;

impl Render for ResizeRail {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// How far the inner edge is dragged before the rail switches width.
const RESIZE_STEP: f32 = 40.;

/// An app being dragged in the rail.
#[derive(Clone)]
struct DragApp {
    name: String,
    /// The bundle id, or `tile:<plugin>` for a tile.
    bundle: String,
    pinned: bool,
    image: Option<std::sync::Arc<gpui::Image>>,
    /// A tile's icon (a Lucide name), drawn when there's no image.
    icon: Option<String>,
}

impl DragApp {
    fn is_tile(&self) -> bool {
        self.bundle.starts_with("tile:")
    }
}

/// Whether a dragged app is outside the rail now (letting go removes it).
static DRAG_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What follows the pointer while an app is dragged: its icon, and "Remove"
/// once a pinned app is outside the rail.
struct DragGhost {
    app: DragApp,
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let out = self.app.pinned && DRAG_OUT.load(std::sync::atomic::Ordering::Relaxed);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .opacity(if out { 0.6 } else { 0.9 })
            .child(match self.app.image.clone() {
                Some(image) => gpui::img(image).size_8().into_any_element(),
                None => match &self.app.icon {
                    Some(icon) => assets::icon(icon).size_6().text_color(p().fg).into_any_element(),
                    None => div().size_8().rounded_lg().bg(app_color(&self.app.name)).into_any_element(),
                },
            })
            .when(out, |el| {
                el.child(div().px_1p5().rounded_md().bg(p().column).text_xs().text_color(p().fg).child("Remove"))
            })
    }
}

struct Rail {
    /// Where a drag of the rail's inner edge started (or last switched).
    resize_from: Option<f32>,
    /// The rail is switched off (Sidestep stays in the menu bar).
    rail_hidden: bool,
    /// Whether the window is shown as `rail_hidden` says (set when drawing).
    shown_as: Option<bool>,
    /// The first space shown in the bottom row (wide rail), so the current
    /// one stays in view when there are more than fit.
    spaces_first: usize,
    /// The Preferences window, when open.
    prefs_window: Option<gpui::WindowHandle<prefs::Prefs>>,
    /// The rail is wide (room for widget tiles).
    wide: bool,
    /// The rail is on the screen's right edge (the default), else the left.
    right: bool,
    /// The window needs moving to the rail's edge (at start, or after the
    /// setting changed).
    reposition: bool,
    /// Which space each app was last used in.
    last_space: last_space::LastSpace,
    /// The app being dragged, if any.
    dragging: Option<DragApp>,
    /// Where it would drop: which group, and the gap shown in it.
    drop_at: Option<(Group, usize)>,
    /// Where each group's apps were drawn, to find that gap.
    pinned_box: Rc<Cell<Option<Bounds<Pixels>>>>,
    space_box: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The order of unpinned apps (bundle ids), kept by dragging.
    space_order: Vec<String>,
    /// The unpinned apps shown now, in order (bundle ids), for dropping.
    space_shown: Vec<String>,
    /// The two-finger swipe in progress on the rail.
    swipe: swipe::Swipe,
    mods: mods::Mods,
    /// Loaded widget views by folder name (or why one failed).
    widget_views: HashMap<String, Result<gpui::AnyView, String>>,
    /// Plugins in the rail, in place of an app's icon, by bundle id.
    rail_views: HashMap<String, Result<gpui::AnyView, String>>,
    /// On the bottom edge (else on the side `right` says).
    at_bottom: bool,
    /// Where along its edge; how long (None: the whole edge); the space
    /// around it.
    anchor: items::Anchor,
    length: Option<f32>,
    margin: f32,
    /// Which mod each of those is.
    rail_mod: HashMap<String, String>,
    /// The apps area's scroll, and how far it could scroll when last logged.
    apps_scroll: gpui::ScrollHandle,
    apps_overflow: f32,
    /// The pinned apps' and the spaces' sizes along the rail (None: fit
    /// their contents), and where a divider drag started (pointer, size).
    pinned_size: Option<f32>,
    spaces_size: Option<f32>,
    section_from: Option<(f32, f32)>,
    /// The popover the widget was last drawn for.
    widget_popover: Option<Pop>,
    /// Apps kept in the rail, Dock-style.
    pinned_apps: Vec<pinned::App>,
    signals: Vec<Signal>,
    signals_error: Option<String>,
    workspaces: Vec<WorkspaceData>,
    spaces: Vec<spaces::Space>,
    icons: icons::Icons,
    agents: Vec<agents::Agent>,
    look: look::Look,
    /// Browser tabs by bundle id, refreshed when the app's popover opens.
    tabs: HashMap<String, Vec<tabs::Tab>>,
    wm_status: Option<String>,
    expanded: bool,
    /// Kept open, with windows moved over to make room.
    pinned: bool,
    /// Whether the window currently lets clicks through (pointer off the rail).
    click_through: Option<bool>,
    /// The open popover, where it sits (window y), and its drawn bounds.
    popover: Option<Pop>,
    popover_y: f32,
    popover_row_h: f32,
    popover_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// A popover waiting out the hover delay.
    pending: Option<Pop>,
    height: Pixels,
}

impl Rail {
    fn new(wm_started: Result<(), String>, spaces: Vec<spaces::Space>, pinned: bool, height: Pixels, cx: &mut Context<Self>) -> Self {
        let wm_status = wm_started.err();
        if wm_status.is_none() {
            let rx = wm::watch();
            wm::remember_managed();
            cx.spawn(async move |this, cx| {
                while let Ok(update) = rx.recv().await {
                    let alive = this.update(cx, |rail, cx| {
                        match update {
                            Ok(snapshot) => {
                                rail.workspaces = snapshot.workspaces;
                                rail.wm_status = None;
                                rail.last_space.observe(&rail.workspaces, pin::frontmost_bundle().as_deref());
                            }
                            Err(e) => rail.wm_status = Some(e),
                        }
                        cx.notify();
                    });
                    if alive.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        // herdr's picture for herdr mods, read while Herdr's popover is open.
        let (herdr_tx, herdr_rx) = async_channel::unbounded::<()>();
        std::thread::spawn(move || {
            loop {
                if HERDR_OPEN.load(std::sync::atomic::Ordering::Relaxed) && herdr_compat::poll() && herdr_tx.send_blocking(()).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(if HERDR_OPEN.load(std::sync::atomic::Ordering::Relaxed) { 1500 } else { 300 }));
            }
        });
        cx.spawn(async move |this, cx| {
            while herdr_rx.recv().await.is_ok() {
                if this.update(cx, |rail, cx| rail.mods.refresh("herdr:asks", cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // Sidestep in the menu bar: a way in that doesn't need the rail. Made
        // once launch has finished: made earlier, macOS never lays it out (it
        // stays 0 points tall).
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let Some(menu_rx) = cx.update(|_| menubar::install()) else { return };
            while let Ok(command) = menu_rx.recv().await {
                let alive = this.update(cx, |rail, cx| match command {
                    menubar::Command::Preferences => rail.run(&items::Do::OpenPreferences, cx),
                    menubar::Command::ToggleRail => rail.run(&items::Do::ToggleRail, cx),
                    menubar::Command::SwitchSpace(i) => rail.run(&items::Do::SwitchSpace(i), cx),
                    menubar::Command::Quit => cx.quit(),
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let agent_rx = agents::watch();
        cx.spawn(async move |this, cx| {
            while let Ok(list) = agent_rx.recv().await {
                if this.update(cx, |rail, cx| {
                    rail.agents = list;
                    cx.notify();
                }).is_err() {
                    break;
                }
            }
        })
        .detach();
        let rx = signals::watch();
        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv().await {
                let alive = this.update(cx, |rail, cx| {
                    match update {
                        Ok(list) => {
                            rail.signals = list;
                            rail.signals_error = None;
                        }
                        Err(e) => rail.signals_error = Some(e),
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        // Ages and snooze expiry move with the clock.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Rail { resize_from: None, rail_hidden: saved_hidden(), shown_as: None, spaces_first: 0, prefs_window: None, rail_views: HashMap::new(), rail_mod: HashMap::new(), apps_scroll: gpui::ScrollHandle::new(), apps_overflow: -1., pinned_size: saved_size("pinned_size"), spaces_size: saved_size("spaces_size"), section_from: None, wide: wide_rail(), right: saved_side() != items::Side::Left, at_bottom: saved_side() == items::Side::Bottom, anchor: saved_anchor(), length: saved_length(), margin: saved_margin(), reposition: true, last_space: last_space::LastSpace::load(), dragging: None, drop_at: None, pinned_box: Rc::default(), space_box: Rc::default(), space_order: order::load(), space_shown: Vec::new(), swipe: swipe::Swipe::default(), mods: mods::Mods::new(cx), widget_views: HashMap::new(), widget_popover: None, pinned_apps: pinned::load(), signals: Vec::new(), signals_error: None, workspaces: Vec::new(), spaces, icons: icons::Icons::default(), agents: Vec::new(), look: look::load(), tabs: HashMap::new(), wm_status, expanded: pinned, pinned, click_through: None, popover: None, popover_y: 0., popover_row_h: 36., popover_bounds: Rc::default(), pending: None, height }
    }

    /// Saves the spaces (Preferences › Spaces); Rift's config follows.
    fn save_spaces(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = spaces::save(&self.spaces) {
            eprintln!("sidestep: cannot save spaces: {e}");
        }
        cx.notify();
    }

    fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        self.pinned = !self.pinned;
        self.expanded = self.pinned;
        self.close_popover();
        settings::set("rail", "wide", serde_json::Value::from(self.pinned));
        self.sync_gap();
        cx.notify();
    }

    /// The pointer came to rest on a row: open its popover after the hover
    /// delay, or at once if one is already open.
    fn hover(&mut self, pop: Option<Pop>, y: f32, cx: &mut Context<Self>) {
        if self.popover.is_some() {
            if self.popover != pop {
                self.open(pop, cx);
                self.popover_y = y;
                cx.notify();
            }
            self.pending = None;
            return;
        }
        self.pending = pop.clone();
        let Some(pop) = pop else { return };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            let _ = this.update(cx, |rail, cx| {
                if rail.pending.as_ref() == Some(&pop) {
                    let pop = rail.pending.take();
                    rail.open(pop, cx);
                    rail.popover_y = y;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens a popover, fetching anything it shows that isn't live already.
    fn open(&mut self, pop: Option<Pop>, cx: &mut Context<Self>) {
        if let Some(Pop::App { bundle: Some(bundle), .. }) = &pop {
            if tabs::is_browser(bundle) {
                let bundle = bundle.clone();
                let (tx, rx) = async_channel::bounded(1);
                let b = bundle.clone();
                std::thread::spawn(move || {
                    let _ = tx.send_blocking(tabs::list(&b));
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(result) = rx.recv().await {
                        let _ = this.update(cx, |rail, cx| {
                            match result {
                                Ok(list) => {
                                    rail.tabs.insert(bundle, list);
                                }
                                Err(e) => eprintln!("sidestep: cannot read tabs of {bundle}: {e}"),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
        }
        self.popover = pop;
    }

    fn close_popover(&mut self) {
        self.popover = None;
        self.popover_bounds.set(None);
        self.pending = None;
    }

    /// Names beside icons: the Wide setting, on a side (the bottom rail is
    /// icons only).
    fn labels(&self) -> bool {
        self.expanded && !self.at_bottom
    }

    fn side(&self) -> items::Side {
        if self.at_bottom {
            items::Side::Bottom
        } else if self.right {
            items::Side::Right
        } else {
            items::Side::Left
        }
    }

    /// The size along the rail of one row: its height on a side, its width
    /// on the bottom.
    fn pitch(&self) -> f32 {
        if self.at_bottom { RAIL } else { TILE }
    }

    /// A divider between sections that drags to resize them.
    fn divider(&self, pinned: bool, line: gpui::AnyElement) -> gpui::Stateful<gpui::Div> {
        div()
            .id(if pinned { "divider-pinned" } else { "divider-spaces" })
            .flex_none()
            .cursor(if self.at_bottom { gpui::CursorStyle::ResizeLeftRight } else { gpui::CursorStyle::ResizeUpDown })
            .child(line)
            .on_drag(ResizeSection { pinned }, |d, _, _, cx| cx.new(|_| ResizeSection { pinned: d.pinned }))
    }

    /// Reads the rail's settings again (settings.json changed: edited in
    /// Preferences or by hand) and applies them.
    fn reload_settings(&mut self, cx: &mut Context<Self>) {
        let side = saved_side();
        self.at_bottom = side == items::Side::Bottom;
        if !self.at_bottom {
            self.right = side == items::Side::Right;
        }
        self.anchor = saved_anchor();
        self.length = saved_length();
        self.margin = saved_margin();
        self.pinned_size = saved_size("pinned_size");
        self.spaces_size = saved_size("spaces_size");
        if let Some(wide) = settings::get("rail", "wide").and_then(|v| v.as_bool()) {
            self.pinned = wide;
            self.expanded = wide;
        }
        self.rail_hidden = saved_hidden();
        // The windows mod's settings: spaces (and Rift's copy of them) and
        // the apps pinned to all spaces.
        let spaces = spaces::load();
        if spaces != self.spaces {
            if let Err(e) = spaces::sync_rift_config(&spaces) {
                eprintln!("sidestep: cannot update Rift's config: {e}");
            }
            self.spaces = spaces;
        }
        self.pinned_apps = pinned::load();
        self.reposition = true;
        self.sync_gap();
        // Mods read their settings as they draw.
        cx.refresh_windows();
        cx.notify();
    }

    /// Tells Rift how much room the rail takes.
    fn sync_gap(&self) {
        rail_gaps(self.side(), self.pinned, self.margin, self.rail_hidden);
    }

    /// The rail's rectangle in its window: x, y, width, height.
    fn rect(&self, win: gpui::Size<Pixels>) -> (f32, f32, f32, f32) {
        let (ww, wh) = (win.width.as_f32(), win.height.as_f32());
        let m = self.margin;
        let thick = if self.at_bottom { RAIL } else { rail_width(self.labels(), self.wide) };
        let avail = if self.at_bottom { ww - 2. * m } else { wh - 2. * m };
        let len = self.length.map_or(avail, |l| l.clamp(MIN_LENGTH.min(avail), avail.max(0.)));
        let start = m + match self.anchor {
            items::Anchor::Start => 0.,
            items::Anchor::Center => (avail - len) / 2.,
            items::Anchor::End => avail - len,
        };
        if self.at_bottom {
            (start, wh - thick - m, len, thick)
        } else {
            (if self.right { ww - thick - m } else { m }, start, thick, len)
        }
    }

    /// Makes a row open `pop` on hover. The popover lines up with the row's
    /// own position, measured as it is drawn.
    fn hoverable(&self, row: gpui::Stateful<gpui::Div>, pop: Option<Pop>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        self.hoverable_with_menu(row, pop, None, cx)
    }

    /// As [`Self::hoverable`], and a right-click opens `menu` at the row.
    fn hoverable_with_menu(
        &self,
        row: gpui::Stateful<gpui::Div>,
        pop: Option<Pop>,
        menu: Option<Pop>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let measured = bounds.clone();
        let menu_bounds = bounds.clone();
        let is_menu_open = menu.is_some() && self.popover == menu;
        let row = row.when_some(menu, |el, menu| {
            el.on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |rail, _, window, cx| {
                    let mouse = if rail.at_bottom { window.mouse_position().x } else { window.mouse_position().y };
                    let (y, h) = menu_bounds.get().map(|b| along(rail.at_bottom, b)).unwrap_or((mouse.as_f32() - 18., 36.));
                    rail.pending = None;
                    rail.popover = Some(menu.clone());
                    rail.popover_y = y;
                    rail.popover_row_h = h;
                    cx.notify();
                }),
            )
        });
        let _ = is_menu_open;
        // The row whose popover is open stays lit.
        let is_open = pop.is_some() && self.popover == pop;
        let _ = is_open;
        row.relative()
            .child(
                gpui::canvas(move |b, _, _| measured.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .on_hover(cx.listener(move |rail, hovered: &bool, window, cx| {
                if *hovered && !cx.has_active_drag() {
                    let mouse = if rail.at_bottom { window.mouse_position().x } else { window.mouse_position().y };
                    let (y, h) = bounds.get().map(|b| along(rail.at_bottom, b)).unwrap_or((mouse.as_f32() - 18., 36.));
                    rail.popover_row_h = h;
                    rail.hover(pop.clone(), y, cx);
                }
            }))
    }

    /// An app's icon in the rail: a dot when it's running, a ring when it's
    /// in front, hover for its windows or tabs, click to show or launch it,
    /// right-click for its menu.
    fn app_row(&mut self, e: AppEntry, expanded: bool, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let AppEntry { name, bundle, here, elsewhere, running, pinned, .. } = e;
        let image = bundle.as_deref().and_then(|b| self.icons.get(b));
        let drag_image = image.clone();
        let is_herdr = name.eq_ignore_ascii_case("herdr");
        let focused = here.as_ref().is_some_and(|_| {
            self.workspaces.iter().filter(|w| w.is_active).flat_map(|w| &w.windows).any(|x| x.is_focused && x.app_name.as_deref() == Some(&name))
        });
        let tile_w = icon_col(expanded, self.wide) - (RAIL - TILE);
        let icon = div()
            .w(px(tile_w))
            .h(px(TILE))
            .rounded_xl()
            .flex()
            .items_center()
            .justify_center()
            .when(focused, |el| el.bg(tile_current()))
            .child(match self.rail_views.get(bundle.as_deref().unwrap_or_default()).and_then(|v| v.as_ref().ok()).cloned() {
                // A plugin in the icon's place.
                Some(view) => view.into_any_element(),
                None => match image {
                Some(image) => gpui::img(image).size_7().into_any_element(),
                None => div()
                    .size_6()
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .bg(app_color(&name))
                    .child(initials(&name))
                    .into_any_element(),
                },
            });
        let herdr_state = self.agents.iter().filter(|a| a.is_agent).map(|a| a.activity).min();
        let badge = if is_herdr {
            match herdr_state {
                Some(agents::Activity::Blocked) => Some(("circle-alert", HIGH)),
                Some(agents::Activity::Error) => Some(("circle-x", HIGH)),
                Some(agents::Activity::Working) => Some(("loader", NORMAL)),
                _ => None,
            }
        } else {
            None
        };
        let icon = div().relative().child(icon).when_some(badge, |el, (name, color)| {
            el.child(
                div()
                    .absolute()
                    .bottom(px(-2.))
                    .right(px(-2.))
                    .rounded_full()
                    .bg(p().rail)
                    .child(assets::icon(name).size_3p5().text_color(rgb(color))),
            )
        });
        let window_count = self
            .workspaces
            .iter()
            .flat_map(|w| &w.windows)
            .filter(|x| bundle.as_deref().is_some_and(|b| x.bundle_id.as_deref() == Some(b)) || x.app_name.as_deref() == Some(&name))
            .count();
        let browser = bundle.as_deref().is_some_and(tabs::is_browser);
        let has_windows = window_count > 0;
        let has_widget = self.widget_for(&name, bundle.as_deref()).0.is_some();
        let pop = if is_herdr && !self.agents.is_empty() {
            Some(Pop::Herdr)
        } else if has_widget || (has_windows && (browser || window_count > 1)) {
            Some(Pop::App { name: name.clone(), bundle: bundle.clone() })
        } else {
            (!expanded).then(|| Pop::Tag { key: format!("app-{name}"), title: name.clone(), hint: None })
        };
        let opens = matches!(pop, Some(Pop::Herdr | Pop::App { .. }));
        let label = div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().flex_1().truncate().text_color(if focused { p().fg } else { p().muted }).child(name.clone()));
        let _ = opens;
        // Show the window here, else the one in another space, else launch
        // or reopen the app.
        let action = match (&here, &elsewhere, &bundle) {
            (Some(win), _, _) => Some(items::Do::FocusWindow { space: None, window: win.id, server_id: win.window_server_id }),
            // Pinned: in every space, so its window comes to this one.
            (None, Some((_, win)), _) if pinned && win.window_server_id.is_some() => Some(items::Do::BringWindow {
                window: win.id,
                server_id: win.window_server_id.unwrap_or_default(),
                to: self.workspaces.iter().find(|w| w.is_active).map(|w| w.index).unwrap_or(0),
            }),
            (None, Some((index, win)), _) => {
                Some(items::Do::FocusWindow { space: Some(*index), window: win.id, server_id: win.window_server_id })
            }
            (None, None, Some(bundle)) => Some(items::Do::OpenApp(bundle.clone())),
            (None, None, None) => None,
        };
        let menu = bundle.clone().map(|bundle| Pop::Menu { name: name.clone(), bundle, pinned, running });
        let lit = (pop.is_some() && self.popover == pop) || (menu.is_some() && self.popover == menu);
        let col = icon_col(expanded, self.wide);
        let row = row_in(format!("app-{name}").into(), expanded, col, lit, icon, label)

            // Running: a small triangle at the rail's left edge, pointing in.
            // Only pinned apps need it; the rest are running by being here.
            .when(running && pinned, |el| {
                el.child(
                    if self.at_bottom {
                        // On the bottom: under the icon, pointing up.
                        assets::icon("sidestep-running-up").absolute().bottom(px(-6.)).left(px((RAIL - 8.) / 2.)).w(px(8.)).h(px(4.)).text_color(p().dim)
                    } else if self.right && expanded {
                        // With labels, the right edge is the label's: the
                        // triangle moves to the row's left edge, pointing in.
                        assets::icon("sidestep-running").absolute().left_0().top(px((TILE - 8.) / 2.)).w(px(4.)).h(px(8.)).text_color(p().dim)
                    } else if self.right {
                        assets::icon("sidestep-running-left").absolute().right_0().top(px((TILE - 8.) / 2.)).w(px(4.)).h(px(8.)).text_color(p().dim)
                    } else {
                        assets::icon("sidestep-running").absolute().left_0().top(px((TILE - 8.) / 2.)).w(px(4.)).h(px(8.)).text_color(p().dim)
                    },
                )
            });
        let drag = bundle.clone().map(|bundle| DragApp { name: name.clone(), bundle, pinned, image: drag_image, icon: None });
        self.hoverable_with_menu(row, pop, menu, cx)
            .when_some(action, |el, action| el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&action, cx))))
            // Drag to reorder, to pin, or (pinned) out of the rail to remove.
            .when_some(drag, |el, drag| {
                el.on_drag(drag, |app, _, _, cx| cx.new(|_| DragGhost { app: app.clone() }))
            })
    }

    /// Puts a dragged app in the gap among this space's apps: unpinned if it
    /// was pinned, and the order saved.
    fn place_space(&mut self, app: &DragApp, index: usize, cx: &mut Context<Self>) {
        DRAG_OUT.store(false, std::sync::atomic::Ordering::Relaxed);
        self.dragging = None;
        self.drop_at = None;
        if app.pinned {
            self.pinned_apps = pinned::without(&self.pinned_apps, &app.bundle);
            pinned::save(&self.pinned_apps);
        }
        self.space_order = order::reordered(&self.space_order, &self.space_shown, &app.bundle, index);
        order::save(&self.space_order);
        cx.notify();
    }

    /// A group of app rows that takes drops, with a gap where a dragged app
    /// would land.
    fn drop_group(&self, group: Group, rows: Vec<gpui::AnyElement>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut rows = rows;
        if let Some((g, i)) = self.drop_at
            && g == group
        {
            let room = if self.at_bottom { div().w(px(RAIL)).h(px(TILE)) } else { div().h(px(TILE)) };
            rows.insert(i.min(rows.len()), room.flex_none().into_any_element());
        }
        let bottom = self.at_bottom;
        let rows: Vec<gpui::AnyElement> =
            if bottom { rows.into_iter().map(|r| div().flex_none().child(r).into_any_element()).collect() } else { rows };
        let measured = match group {
            Group::Pinned => self.pinned_box.clone(),
            Group::Space => self.space_box.clone(),
        };
        div()
            .id(match group {
                Group::Pinned => "pinned",
                Group::Space => "space-apps",
            })
            .relative()
            .flex()
            // Never squeezed: in a short rail the group keeps its rows' size
            // and the apps area around it scrolls.
            .flex_none()
            .when(!bottom, |el| el.flex_col().min_h_4())
            // Room to drop into when the group is empty.
            .when(bottom, |el| el.items_center().h_full().min_w_4())
            .child(
                gpui::canvas(move |b, _, _| measured.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .children(rows)
            .on_drop(cx.listener(move |rail, app: &DragApp, _, cx| {
                let i = match rail.drop_at {
                    Some((g, i)) if g == group => i,
                    _ => usize::MAX,
                };
                match group {
                    Group::Pinned => rail.place_pinned(app, i, cx),
                    Group::Space => rail.place_space(app, i, cx),
                }
            }))
    }

    /// Puts a dragged app in the gap among the pinned ones (`index` counts
    /// the pinned apps as shown, without the dragged one).
    fn place_pinned(&mut self, app: &DragApp, index: usize, cx: &mut Context<Self>) {
        DRAG_OUT.store(false, std::sync::atomic::Ordering::Relaxed);
        self.dragging = None;
        self.drop_at = None;
        // Pinning a tile isn't defined yet: it goes back to its place.
        if app.is_tile() {
            cx.notify();
            return;
        }
        self.pinned_apps = pinned::inserted(&self.pinned_apps, pinned::App { name: app.name.clone(), bundle: app.bundle.clone() }, index);
        pinned::save(&self.pinned_apps);
        cx.notify();
    }

    /// The widget an app's popover shows: its own, else a preview when it has
    /// exactly one window (with that window, for the preview).
    fn widget_for(&self, name: &str, bundle: Option<&str>) -> (Option<String>, Option<mods::Target>) {
        // No route for the popover ("none", as for browsers): the window or
        // tab list.
        let Some(plugin) = bundle.and_then(|b| mods::for_app(b, name, mods::Place::Popover)) else {
            return (None, None);
        };
        let mine = |x: &&rift_client::WindowData| bundle.is_some_and(|b| x.bundle_id.as_deref() == Some(b)) || x.app_name.as_deref() == Some(name);
        let windows: Vec<_> = self.workspaces.iter().flat_map(|w| &w.windows).filter(mine).collect();
        // The biggest window gets the picture; the others stay rows below it.
        let area = |x: &&&rift_client::WindowData| (x.frame.size.width * x.frame.size.height) as i64;
        let target = windows
            .iter()
            .filter(|x| x.window_server_id.is_some())
            .max_by_key(area)
            .map(|big| mods::Target { id: big.window_server_id.unwrap_or_default(), title: big.title.clone(), app: name.to_string() });
        // The window picture needs a window; other plugins don't.
        if target.is_none() && plugin == mods::WINDOW {
            return (None, None);
        }
        (Some(plugin), target)
    }

    /// The spaces section, sized: its size along the rail (None: all of
    /// them), and how far its list slides to keep the current space in view.
    /// It never scrolls by hand: a two-finger swipe switches spaces, and the
    /// list follows.
    fn spaces_window(&mut self, pitch: f32) -> (Option<f32>, f32) {
        let count = self.workspaces.len().max(1);
        let size = self.spaces_size.map(|s| s.min(pitch * count as f32));
        let fit = size.map_or(count, |s| ((s / pitch).floor() as usize).max(1));
        let active = self.workspaces.iter().position(|w| w.is_active).unwrap_or(0);
        self.spaces_first = swipe::visible_from(self.spaces_first, active, fit);
        (size, self.spaces_first as f32 * pitch)
    }

    /// The bottom of the rail: spaces and the Preferences gear.
    fn bottom(&mut self, spaces: Vec<gpui::Stateful<gpui::Div>>, expanded: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        // Two fingers on the spaces: the next or previous space, along the
        // way they're laid out.
        let horizontal = expanded || self.at_bottom;
        let swipe = cx.listener(move |rail, e: &gpui::ScrollEvent, _, cx| {
            let d = e.delta.pixel_delta(px(16.));
            let phase = match e.touch_phase {
                gpui::TouchPhase::Started => swipe::Phase::Started,
                gpui::TouchPhase::Ended => swipe::Phase::Ended,
                _ => swipe::Phase::Moved,
            };
            let (dx, dy) = if horizontal { (d.x.as_f32(), 0.) } else { (0., d.y.as_f32()) };
            let Some(step) = rail.swipe.feed(dx, dy, phase) else { return };
            // The highlight moves with the fingers (right goes right, down
            // goes down), like a slider, not like turning a page.
            let step = -step;
            let count = rail.workspaces.len();
            let active = rail.workspaces.iter().position(|w| w.is_active).unwrap_or(0);
            if let Some(i) = swipe::target(active, step, count) {
                let index = rail.workspaces[i].index;
                rail.run(&items::Do::SwitchSpace(index), cx);
            }
        });
        let gear_pop = Some(Pop::Tag { key: "preferences".into(), title: "Preferences".into(), hint: None });
        let gear_icon = div().size_7().flex().items_center().justify_center().child(assets::icon("settings").size_4().text_color(p().muted));
        if self.at_bottom {
            // On the bottom rail: the spaces side by side, a line, the gear.
            let gear = self
                .hoverable(row_in("settings".into(), false, RAIL, false, gear_icon, label_placeholder()), gear_pop, cx)
                .on_click(cx.listener(|rail, _, _, cx| rail.run(&items::Do::OpenPreferences, cx)));
            let (size, shift) = self.spaces_window(RAIL);
            return div()
                .min_w_0()
                .flex()
                .items_center()
                .child(
                    div()
                        .id("spaces")
                        .min_w_0()
                        .overflow_hidden()
                        .when_some(size, |el, w| el.w(px(w)).flex_none())
                        .on_scroll(swipe)
                        .child(div().flex().items_center().ml(px(-shift)).children(spaces)),
                )
                .child(div().flex_none().w(px(1.)).h(px(TILE - 12.)).mx(px(4.)).bg(p().border))
                .child(gear)
                .into_any_element();
        }
        if expanded {
            let gear = div()
                .id("settings")
                .group("rail-row")
                .size(px(TILE))
                .flex_none()
                .rounded_xl()
                .flex()
                .items_center()
                .justify_center()
                .hover(|st| st.bg(tile_hovered()))
                .child(gear_icon);
            let gear = self.hoverable(gear, gear_pop, cx).on_click(cx.listener(|rail, _, _, cx| rail.run(&items::Do::OpenPreferences, cx)));
            // More spaces than fit: the row slides to keep the current one in
            // view. It never scrolls by hand: a two-finger swipe here switches
            // spaces, and one gesture shouldn't do both. The gear stays put
            // after a thin line.
            let active = self.workspaces.iter().position(|w| w.is_active).unwrap_or(0);
            self.spaces_first = swipe::visible_from(self.spaces_first, active, SPACES_FIT);
            let shift = self.spaces_first as f32 * SPACE_PITCH;
            return div()
                .flex()
                .items_center()
                .gap_1()
                .px(px((RAIL - TILE) / 2.))
                .w(px(EXPANDED))
                .child(
                    div()
                        .id("spaces")
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .on_scroll(swipe)
                        .child(
                            // Tight enough that four spaces fit beside the gear.
                            div().flex().gap_0p5().ml(px(-shift)).children(spaces),
                        ),
                )
                .child(div().flex_none().w(px(1.)).h(px(TILE - 16.)).mx_1().bg(p().border))
                .child(gear)
                .into_any_element();
        }
        let col = icon_col(expanded, self.wide);
        let gear = self
            .hoverable(row_in("settings".into(), false, col, false, gear_icon, label_placeholder()), gear_pop, cx)
            .on_click(cx.listener(|rail, _, _, cx| rail.run(&items::Do::OpenPreferences, cx)));
        let (size, shift) = self.spaces_window(TILE);
        div()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("spaces")
                    .min_h_0()
                    .overflow_hidden()
                    .when_some(size, |el, h| el.h(px(h)).flex_none())
                    .on_scroll(swipe)
                    .child(div().flex().flex_col().mt(px(-shift)).children(spaces)),
            )
            .child(group_line_in(rail_width(expanded, self.wide)))
            .child(gear)
            .into_any_element()
    }

    /// A tile in the rail: named and iconed by its plugin, in its space.
    /// Click brings it forward; right-click offers Close. No popover: the
    /// tile is already on screen (collapsed, hovering names it).
    fn tile_row(&mut self, win: rift_client::WindowData, expanded: bool, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let plugin = mods::by_tile_title(&win.title);
        let title = win.title.strip_prefix("Sidestep · ").unwrap_or(&win.title).to_string();
        let icon_name = plugin.as_deref().and_then(mods::icon).filter(|i| assets::has_icon(i)).unwrap_or_else(|| "app-window".into());
        let focused = win.is_focused;
        let col = icon_col(expanded, self.wide);
        let tile_w = col - (RAIL - TILE);
        let icon = div()
            .w(px(tile_w))
            .h(px(TILE))
            .rounded_xl()
            .flex()
            .items_center()
            .justify_center()
            .when(focused, |el| el.bg(tile_current()))
            .child(assets::icon(&icon_name).size_5().text_color(if focused { p().fg } else { p().muted }));
        let label = div().truncate().text_color(if focused { p().fg } else { p().muted }).child(title.clone());
        let pop = (!expanded).then(|| Pop::Tag { key: format!("tile-{}", win.id.idx), title: title.clone(), hint: None });
        let menu = Some(Pop::TileMenu { title: title.clone(), pid: win.id.pid });
        let lit = (pop.is_some() && self.popover == pop) || self.popover == menu;
        let focus = items::Do::FocusWindow { space: None, window: win.id, server_id: win.window_server_id };
        let row = row_in(format!("tile-{}", win.id.idx).into(), expanded, col, lit, icon, label);
        let drag = DragApp { name: title.clone(), bundle: tile_key(&win.title), pinned: false, image: None, icon: Some(icon_name.clone()) };
        self.hoverable_with_menu(row, pop, menu, cx)
            .on_click(cx.listener(move |rail, _, _, cx| rail.run(&focus, cx)))
            // Dragged among this space's apps and tiles, in the saved order.
            .on_drag(drag, |app, _, _, cx| cx.new(|_| DragGhost { app: app.clone() }))
    }

    /// An app's popover items: a browser's tabs, otherwise its windows.
    fn app_items(&self, name: &str, bundle: Option<&str>) -> Vec<items::Item> {
        if let Some(bundle) = bundle.filter(|b| tabs::is_browser(b)) {
            return self.tabs.get(bundle).map(|list| items::tabs(bundle, list)).unwrap_or_default();
        }
        // Which of the app's windows is in front, from the window server.
        let pid = self.workspaces.iter().flat_map(|w| &w.windows).find(|x| x.app_name.as_deref() == Some(name)).map(|x| x.id.pid);
        items::windows(name, &self.workspaces, &self.spaces, pid.and_then(pin::front_window_of))
    }

    /// What clicking an icon does, for the popover showing it: show the app's
    /// window, or switch to the space.
    fn open_action(&self, pop: &Pop) -> Option<items::Do> {
        match pop {
            Pop::App { name, .. } => items::open_app(name, &self.workspaces),
            Pop::Herdr => items::open_app("Herdr", &self.workspaces),
            Pop::Menu { bundle, .. } => Some(items::Do::OpenApp(bundle.clone())),
            Pop::TileMenu { .. } => None,
            Pop::Tag { key, .. } if key.starts_with("app-") => items::open_app(&key["app-".len()..], &self.workspaces),
            Pop::Tag { key, .. } if key.starts_with("ws-") => {
                let w = self.workspaces.iter().find(|w| format!("ws-{}", w.id) == *key)?;
                Some(items::Do::SwitchSpace(w.index))
            }
            _ => None,
        }
    }

    /// Runs an item's action, the same from every place.
    fn run(&mut self, action: &items::Do, cx: &mut Context<Self>) {
        use items::Do;
        match action {
            Do::FocusWindow { space, window, server_id } => {
                let mut cmds = Vec::new();
                if let Some(index) = space {
                    cmds.push(RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(*index)));
                }
                cmds.push(RiftCommand::Reactor(ReactorCommand::FocusWindow { window_id: *window, window_server_id: *server_id }));
                wm::commands(cmds);
                // Rift may not announce a switch between one app's windows;
                // redraw once the window has come forward.
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
            Do::SwitchSpace(index) => {
                wm::command(RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(*index)))
            }
            Do::BringWindow { window, server_id, to } => {
                wm::commands(vec![
                    RiftCommand::Layout(rift_client::LayoutCommand::MoveWindowToWorkspace {
                        workspace: rift_client::WorkspaceSelector::Index(*to),
                        follow: false,
                        window_id: Some(*server_id),
                    }),
                    RiftCommand::Reactor(ReactorCommand::FocusWindow { window_id: *window, window_server_id: Some(*server_id) }),
                ]);
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
            Do::FocusTab { bundle, tab } => {
                let tab = tabs::Tab { window: tab.window, index: tab.index, title: String::new(), url: String::new(), active: false };
                tabs::focus(bundle, &tab);
            }
            Do::FocusPane(terminal) => act(&signals::Action::focus_pane(terminal)),
            Do::OpenApp(bundle) => {
                // `open` sends the reopen event, so an app with no windows opens one.
                let _ = Command::new("open").args(["-b", bundle]).spawn();
            }
            Do::Pin { name, bundle } => {
                self.pinned_apps = pinned::with(&self.pinned_apps, pinned::App { name: name.clone(), bundle: bundle.clone() });
                pinned::save(&self.pinned_apps);
                self.close_popover();
                cx.notify();
            }
            Do::Unpin(bundle) => {
                self.pinned_apps = pinned::without(&self.pinned_apps, bundle);
                pinned::save(&self.pinned_apps);
                self.close_popover();
                cx.notify();
            }
            Do::HideApp(bundle) => {
                pin::app_command(bundle, pin::AppCommand::Hide);
                self.close_popover();
                cx.notify();
            }
            Do::QuitApp(bundle) => {
                pin::app_command(bundle, pin::AppCommand::Quit);
                self.close_popover();
                // Redraw once it's gone.
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(800)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
            Do::RevealApp(bundle) => {
                if let Some(path) = pin::app_path(bundle) {
                    let _ = Command::new("open").args(["-R", &path]).spawn();
                }
                self.close_popover();
                cx.notify();
            }
            Do::ToggleLabels => self.toggle_pinned(cx),
            Do::CloseTile(pid) => {
                let _ = Command::new("kill").arg(pid.to_string()).spawn();
                self.close_popover();
                cx.notify();
            }
            Do::OpenTile(plugin) => {
                tile::open(plugin);
                self.close_popover();
                cx.notify();
            }
            Do::SetSide(side) => {
                if *side != self.side() {
                    self.at_bottom = *side == items::Side::Bottom;
                    if !self.at_bottom {
                        self.right = *side == items::Side::Right;
                    }
                    let name = match side {
                        items::Side::Left => "left",
                        items::Side::Right => "right",
                        items::Side::Bottom => "bottom",
                    };
                    settings::set("rail", "side", serde_json::Value::from(name));
                    // Lengths along one edge don't carry to another.
                    self.length = None;
                    settings::set("rail", "length", serde_json::Value::Null);
                    self.sync_gap();
                    self.reposition = true;
                    self.close_popover();
                    cx.notify();
                }
            }
            Do::SetAnchor(anchor) => {
                self.anchor = *anchor;
                let name = match anchor {
                    items::Anchor::Start => "start",
                    items::Anchor::Center => "center",
                    items::Anchor::End => "end",
                };
                settings::set("rail", "anchor", serde_json::Value::from(name));
                self.close_popover();
                cx.notify();
            }
            Do::SetLength(length) => {
                self.length = *length;
                settings::set("rail", "length", length.map_or(serde_json::Value::Null, |l| serde_json::Value::from(l.round() as f64)));
                cx.notify();
            }
            Do::SetMargin(points) => {
                self.margin = *points as f32;
                settings::set("rail", "margin", serde_json::Value::from(*points));
                self.sync_gap();
                self.close_popover();
                cx.notify();
            }
            Do::ToggleRail => {
                self.rail_hidden = !self.rail_hidden;
                settings::set("rail", "hidden", serde_json::Value::from(self.rail_hidden));
                // Hidden, the rail leaves windows the whole screen.
                self.sync_gap();
                self.close_popover();
                cx.notify();
            }
            Do::OpenPreferences => {
                self.close_popover();
                // Opened once this update is over: Preferences reads the rail
                // as it draws, which it can't while the rail is mid-update.
                let rail = cx.entity().downgrade();
                let existing = self.prefs_window;
                cx.defer(move |cx| {
                    let handle = prefs::open(rail.clone(), existing, cx);
                    let _ = rail.update(cx, |r, _| r.prefs_window = handle);
                });
                cx.notify();
            }
            Do::MoveWindows { windows, to } => {
                wm::commands(
                    windows
                        .iter()
                        .map(|id| {
                            RiftCommand::Layout(rift_client::LayoutCommand::MoveWindowToWorkspace {
                                workspace: rift_client::WorkspaceSelector::Index(*to),
                                follow: false,
                                window_id: Some(*id),
                            })
                        })
                        .collect(),
                );
                self.close_popover();
                cx.notify();
            }
            Do::AddSpace => {
                if self.spaces.len() < 9 {
                    let n = self.spaces.len() + 1;
                    self.spaces.push(spaces::Space { name: format!("Space {n}"), icon: "circle".into(), apps: Vec::new() });
                    self.save_spaces(cx);
                }
            }
            Do::RemoveSpace(i) => {
                // There's always at least one.
                if self.spaces.len() > 1 && *i < self.spaces.len() {
                    self.spaces.remove(*i);
                    self.save_spaces(cx);
                }
            }
            Do::MoveSpace(i, by) => {
                let j = *i as i64 + *by as i64;
                if *i < self.spaces.len() && j >= 0 && (j as usize) < self.spaces.len() {
                    self.spaces.swap(*i, j as usize);
                    self.save_spaces(cx);
                }
            }
            Do::AssignApp { space, bundle } => {
                // One space per app.
                for s in self.spaces.iter_mut() {
                    s.apps.retain(|a| a != bundle);
                }
                if let Some(s) = self.spaces.get_mut(*space) {
                    s.apps.push(bundle.clone());
                }
                self.save_spaces(cx);
                // Its windows open now go there too: that's usually the point.
                let windows: Vec<u32> = self
                    .workspaces
                    .iter()
                    .filter(|w| w.index != *space)
                    .flat_map(|w| &w.windows)
                    .filter(|x| x.bundle_id.as_deref() == Some(bundle.as_str()))
                    .filter_map(|x| x.window_server_id)
                    .collect();
                if !windows.is_empty() {
                    self.run(&items::Do::MoveWindows { windows, to: *space }, cx);
                }
                self.close_popover();
            }
            Do::UnassignApp { space, bundle } => {
                if let Some(s) = self.spaces.get_mut(*space) {
                    s.apps.retain(|a| a != bundle);
                }
                self.save_spaces(cx);
            }
            Do::MovePinned { bundle, by } => {
                if let Some(i) = self.pinned_apps.iter().position(|a| &a.bundle == bundle) {
                    let j = i as i64 + *by as i64;
                    if j >= 0 && (j as usize) < self.pinned_apps.len() {
                        self.pinned_apps.swap(i, j as usize);
                        pinned::save(&self.pinned_apps);
                        cx.notify();
                    }
                }
            }
            Do::SetRailWidth(width) => {
                // Wide is the rail with names; the 96-point middle width is gone.
                let (labels, wide) = match width {
                    items::RailWidth::Narrow => (false, false),
                    items::RailWidth::Wide => (true, false),
                };
                if labels != self.pinned {
                    self.toggle_pinned(cx);
                }
                if wide != self.wide {
                    self.wide = wide;
                    state::set_bool("rail_wide", wide);
                }
                self.sync_gap();
                self.close_popover();
                cx.notify();
            }
            Do::ToggleWide => {
                self.wide = !self.wide;
                state::set_bool("rail_wide", self.wide);
                self.sync_gap();
                self.close_popover();
                cx.notify();
            }
            Do::ToggleSide => {
                self.right = !self.right;
                self.at_bottom = false;
                settings::set("rail", "side", serde_json::Value::from(if self.right { "right" } else { "left" }));
                self.sync_gap();
                self.reposition = true;
                self.close_popover();
                cx.notify();
            }
        }
    }

    /// An item drawn as a row: its glyph, title and subtitle, and a switch
    /// for on/off items. A click runs its main action.
    fn item_row(&self, item: items::Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        use items::{Glyph, Tone};
        let tone = |t: Tone| -> Hsla {
            match t {
                Tone::High => rgb(HIGH).into(),
                Tone::Normal => rgb(NORMAL).into(),
                Tone::Plain => p().fg,
                Tone::Dim => p().dim,
            }
        };
        let glyph = match &item.glyph {
            Glyph::Icon(name) => assets::icon(name)
                .size_4()
                .flex_none()
                .text_color(if item.current { p().fg } else { p().muted })
                .into_any_element(),
            Glyph::Badged { icon, badge, tone: t } => div()
                .relative()
                .flex_none()
                .size_7()
                .rounded_md()
                .bg(raised())
                .flex()
                .items_center()
                .justify_center()
                .child(assets::icon(icon).size_4().text_color(p().muted))
                .child(
                    div()
                        .absolute()
                        .bottom(px(-3.))
                        .right(px(-3.))
                        .rounded_full()
                        .bg(p().column)
                        .child(assets::icon(badge).size_3p5().text_color(tone(*t))),
                )
                .into_any_element(),
        };
        let action = item.main_action().cloned();
        div()
            .id(SharedString::from(item.id.clone()))
            .mx_1p5()
            .px_2()
            .py_1()
            .rounded_md()
            .flex()
            .items_center()
            .gap_2p5()
            .when(item.current, |el| el.bg(raised()))
            .hover(|s| s.bg(raised()))
            .child(glyph)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_color(p().fg).child(item.title.clone()))
                    .when_some(item.subtitle.clone(), |el, s| el.child(div().truncate().text_xs().text_color(p().dim).child(s))),
            )
            .when_some(item.switch, |el, on| el.child(switch(on)))
            .when_some(action, |el, action| el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&action, cx))))
            .into_any_element()
    }

    fn shown_signals(&self) -> Vec<&Signal> {
        let mut shown: Vec<&Signal> = self.signals.iter().filter(|s| !s.hidden()).collect();
        shown.sort_by(|a, b| a.rank().cmp(&b.rank()).then(b.updated.cmp(&a.updated)));
        shown
    }
}

fn act(action: &signals::Action) {
    let spawn = |cmd: &str, args: &[&str]| {
        let _ = Command::new(cmd).args(args).spawn();
    };
    match action.kind.as_str() {
        "focus-pane" => {
            if let Some(t) = &action.terminal {
                spawn("herdr-app", &["do", "pane.focus", "--terminal", t]);
                spawn("open", &["-a", "Herdr"]);
            }
        }
        "open-url" => {
            if let Some(u) = &action.url {
                spawn("open", &[u]);
            }
        }
        "run" => {
            if let Some((cmd, rest)) = action.argv.split_first() {
                let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
                spawn(cmd, &rest);
            }
        }
        _ => {}
    }
}

fn age(iso: &str) -> String {
    let Some(t) = signals::parse_time(iso) else { return String::new() };
    let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..60 => "now".into(),
        60..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

/// Highlights and tiles.
fn raised() -> Hsla {
    p().wash(0.08)
}

/// A wash of the palette's background over Liquid Glass, so text reads on
/// whatever is behind the glass (clear glass over a dark window turns mid
/// gray, which the light palette's text wasn't made for). The glass still
/// shows through.
fn glass_tint(color: Hsla, surface: mods::Surface) -> Hsla {
    color.opacity(surface.tint)
}

/// The bright edge of a glass pane catching light: a thin white line.
fn glass_edge() -> Hsla {
    gpui::hsla(0., 0., 1., if p().dark { 0.18 } else { 0.55 })
}

/// A soft shadow that lifts glass off what's behind it.
fn glass_shadow() -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow {
        color: gpui::hsla(0., 0., 0., if p().dark { 0.35 } else { 0.16 }),
        offset: gpui::point(px(0.), px(6.)),
        blur_radius: px(20.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// The rail's tiles: current (or popover open), and under the pointer. Over
/// a current tile the two add up, so it still answers the pointer.
fn tile_current() -> Hsla {
    p().wash(0.18)
}

fn tile_hovered() -> Hsla {
    p().wash(0.10)
}

/// The rail's rows, and the tile behind each icon.
const TILE: f32 = 40.;
/// Text on the bright signal colors.
const INK: u32 = 0x0f0f11;
const HIGH: u32 = 0xff6961;
const NORMAL: u32 = 0x64d2ff;

/// A stable color per app, until real app icons.
fn app_color(name: &str) -> Hsla {
    let h = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    gpui::hsla((h % 360) as f32 / 360., 0.45, 0.42, 1.)
}

fn initials(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>()
}

/// A Lucide icon and a readable name for a signal's source.
fn source_style(source: &str) -> (&'static str, String) {
    let s = source.to_lowercase();
    if s.contains("herdr") || s.contains("agent") {
        ("bot", "Agent".into())
    } else if s.contains("devonthink") {
        ("file-text", "DEVONthink".into())
    } else if s.contains("mail") {
        ("mail", "Mail".into())
    } else {
        ("bell", source.to_string())
    }
}

/// A small on/off switch.
fn switch(on: bool) -> impl IntoElement {
    div()
        .w(px(28.))
        .h(px(16.))
        .p(px(2.))
        .rounded_full()
        .flex()
        .when(on, |el| el.justify_end())
        .bg(if on { rgb(NORMAL).into() } else { p().wash(0.18) })
        .child(div().size(px(12.)).rounded_full().bg(rgb(0xffffff)))
}

/// How wide the rail is: labels on, else wide or narrow.
fn rail_width(expanded: bool, wide: bool) -> f32 {
    if expanded {
        EXPANDED
    } else if wide {
        WIDE
    } else {
        RAIL
    }
}

/// The width of a row's icon column (and of its tile, less a margin).
fn icon_col(expanded: bool, wide: bool) -> f32 {
    if wide && !expanded { WIDE } else { RAIL }
}

/// Whether the rail is wide (`rail_wide` in state.json, the Settings switch).
fn wide_rail() -> bool {
    // The 96-point middle width is retired: "Wide" is now the rail with
    // names. An old saved `rail_wide` no longer applies.
    false
}

/// One rail row: a fixed 56px icon column, then a label shown when expanded.
/// A rail row. `lit`: its popover is open, so it stays lit while the pointer
/// is in the popover.
fn row(id: SharedString, expanded: bool, lit: bool, icon: impl IntoElement, label: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    row_in(id, expanded, RAIL, lit, icon, label)
}

/// A rail row whose icon column is `col` wide (the wide rail's is wider; the
/// tile behind the icon fills it, less a margin).
fn row_in(id: SharedString, expanded: bool, col: f32, lit: bool, icon: impl IntoElement, label: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(TILE))
        .group("rail-row")
        // With labels, the whole row lights (the label is part of the
        // target); without, the tile behind the icon does, like the current one.
        .when(expanded, |el| el.hover(|s| s.bg(tile_hovered())).when(lit, |el| el.bg(tile_current())))
        .child(
            div().w(px(col)).flex().justify_center().flex_none().child(
                div()
                    .w(px(col - (RAIL - TILE)))
                    .h(px(TILE))
                    .rounded_xl()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!expanded, |el| {
                        el.when(lit, |el| el.bg(tile_current())).group_hover("rail-row", |s| s.bg(tile_hovered()))
                    })
                    .child(icon),
            ),
        )
        .child(div().flex_1().min_w_0().when(expanded, |el| el.pr(px(LABEL_MARGIN))).when(!expanded, |el| el.opacity(0.)).child(label))
}

/// An empty label, for rows that never show one.
fn label_placeholder() -> impl IntoElement {
    div()
}

/// The line between groups of icons with labels off: nearly edge to edge,
/// 3pt clear of each side inside the rail's 1pt border, the same space above
/// and below.
fn group_line() -> impl IntoElement {
    group_line_in(RAIL)
}

fn group_line_in(width: f32) -> impl IntoElement {
    div().flex_none().my(px(8.)).ml(px(3.)).w(px(width - 2. - 6.)).h(px(1.)).bg(p().border)
}

fn section(title: &str, expanded: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .h_6()
        .mt_3()
        .mx_1p5()
        .text_xs()
        .text_color(p().dim)
        .child(
            div()
                .w(px(RAIL - 12.))
                .flex_none()
                .flex()
                .justify_center()
                .child(div().w_4().h(px(1.)).bg(p().border).when(expanded, |el| el.opacity(0.))),
        )
        .child(div().flex_1().truncate().when(!expanded, |el| el.opacity(0.)).child(title.to_string()))
}

impl Render for Rail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The rail's and popovers' looks are theirs: their mods' surfaces.
        let liquid = pin::has_liquid_glass();
        let rail_surface = mods::surface("rail").unwrap_or_default();
        let pop_surface = mods::surface("popover").unwrap_or(mods::Surface { radius: 14., ..Default::default() });
        let rail_glass = liquid && rail_surface.glass;
        let pop_glass = liquid && pop_surface.glass;
        // Text fits the clearest glass it's drawn on.
        let clearest = [(rail_glass, rail_surface.tint), (pop_glass, pop_surface.tint)]
            .into_iter()
            .filter(|(g, _)| *g)
            .map(|(_, t)| t)
            .reduce(f32::min);
        palette::set_glass_tint(clearest);
        // How far the apps can scroll, logged when it changes (to find why
        // a short rail might not scroll).
        let overflow = { let m = self.apps_scroll.max_offset(); m.y.as_f32().max(m.x.as_f32()) };
        if (overflow - self.apps_overflow).abs() > 1. {
            self.apps_overflow = overflow;
            eprintln!("sidestep: apps can scroll {overflow:.0} pt");
        }
        // Move the window to the rail's edge (at start, or after the setting
        // changed).
        if self.reposition {
            self.reposition = false;
            pin::place_rail(window, self.right, self.at_bottom, SIDE_WINDOW as f64, BOTTOM_WINDOW as f64);
        }
        // Switched off: the window goes; back on: it returns.
        if self.shown_as != Some(!self.rail_hidden) {
            self.shown_as = Some(!self.rail_hidden);
            pin::set_visible(window, !self.rail_hidden);
        }
        // What the menu bar item shows next time it opens.
        let active = self.workspaces.iter().find(|w| w.is_active).map(|w| w.index);
        menubar::update(menubar::Snapshot {
            spaces: self.spaces.iter().enumerate().map(|(i, s)| (s.name.clone(), Some(i) == active)).collect(),
            rail_shown: !self.rail_hidden,
        });
        // An app's widget, loaded the first time its popover opens.
        // An app with one window and no widget of its own gets a preview.
        let (widget_name, target) = match self.popover.clone() {
            Some(Pop::App { name, bundle }) => self.widget_for(&name, bundle.as_deref()),
            // herdr's Asks panel, when it's installed.
            Some(Pop::Herdr) if herdr_compat::mod_dir("asks").is_some() => (Some("herdr:asks".to_string()), None),
            _ => (None, None),
        };
        HERDR_OPEN.store(self.popover == Some(Pop::Herdr), std::sync::atomic::Ordering::Relaxed);
        let retarget = mods::set_target(target);
        let opened = self.popover != self.widget_popover;
        self.widget_popover = self.popover.clone();
        // Which app the popover's plugin is for (one plugin can match many).
        let popover_props = match &self.popover {
            Some(Pop::App { name, bundle }) => serde_json::json!({"place": "popover", "size": "card", "width": POPOVER - 24., "height": 0, "app": bundle, "name": name}),
            _ => serde_json::json!({"place": "popover", "size": "card", "width": POPOVER - 24., "height": 0}),
        };
        // A popover mod with a surface of its own gets its box drawn.
        let widget_surface = widget_name.as_deref().filter(|n| !n.starts_with("herdr:")).and_then(mods::surface);
        let widget = widget_name.map(|name| {
            if !self.widget_views.contains_key(&name) {
                let loaded = match name.strip_prefix("herdr:") {
                    Some(m) => self.mods.load_herdr_mod(m, window, cx),
                    None => self.mods.load(&name, &name, popover_props.clone(), window, cx),
                };
                if let Err(e) = &loaded {
                    eprintln!("sidestep: widget {name}: {e}");
                }
                self.widget_views.insert(name.clone(), loaded);
            }
            // Opening the popover (or a new window) redraws the widget, so a
            // preview is taken fresh.
            if retarget || opened {
                self.mods.set_props(&name, popover_props.clone(), cx);
                self.mods.refresh(&name, cx);
            }
            self.widget_views[&name].clone()
        });
        let expanded = self.labels();
        // Owned, so drawing rows (which caches icons) can borrow self.
        let active_space = self.workspaces.iter().find(|w| w.is_active).cloned();
        let active = active_space.as_ref();

        // Workspaces: Lucide icons (any text works too), the active one lit.
        let workspaces = self.workspaces.clone();
        let workspaces = workspaces.iter().map(|w| {
            let index = w.index;
            let tile_w = icon_col(expanded, self.wide) - (RAIL - TILE);
            let icon = div()
                .w(px(tile_w))
                .h(px(TILE))
                .rounded_xl()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if w.is_active { p().fg } else { p().muted })
                .when(w.is_active, |el| el.bg(tile_current()))
                .child(match self.spaces.get(w.index).map(|s| s.icon.as_str()) {
                    Some(name) if assets::has_icon(name) => assets::icon(name)
                        .size_4()
                        .text_color(if w.is_active { p().fg } else { p().muted })
                        .into_any_element(),
                    Some(text) => div().child(text.to_string()).into_any_element(),
                    None => div().child((w.index + 1).to_string()).into_any_element(),
                });
            let label = div()
                .flex()
                .justify_between()
                .child(div().truncate().text_color(if w.is_active { p().fg } else { p().muted }).child(
                    self.spaces.get(w.index).map(|s| s.name.clone()).unwrap_or_else(|| w.name.clone()),
                ))
                .child(div().text_xs().text_color(p().dim).when(w.index < 9, |el| el.child(format!("⌥{}", w.index + 1))));
            // Hovering names it, with its shortcut, in every mode.
            let pop = Some(Pop::Tag {
                key: format!("ws-{}", w.id),
                title: self.spaces.get(w.index).map(|s| s.name.clone()).unwrap_or_else(|| w.name.clone()),
                hint: (w.index < 9).then(|| format!("⌥{}", w.index + 1)),
            });
            let lit = self.popover == pop;
            let switch = move |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| {
                wm::command(RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)))
            };
            let _ = label;
            if expanded {
                // Labels on: a tile in the bottom row, side by side.
                let tile = div()
                    .id(SharedString::from(format!("ws-{}", w.id)))
                    .group("rail-row")
                    .size(px(TILE))
                    .flex_none()
                    .rounded_xl()
                    .when(lit, |el| el.bg(tile_current()))
                    .hover(|st| st.bg(tile_hovered()))
                    .child(icon);
                return self.hoverable(tile, pop, cx).on_click(switch);
            }
            let col = icon_col(expanded, self.wide);
            self.hoverable(row_in(format!("ws-{}", w.id).into(), false, col, lit, icon, label_placeholder()), pop, cx).on_click(switch)
        }).collect::<Vec<_>>();

        // Apps, Dock-style: the pinned ones in every space, then the rest of
        // this space's, then other running apps with no windows.
        let running = pin::running_apps();
        let is_running = |bundle: &str| running.iter().any(|(_, b)| b == bundle);
        let matches = |x: &rift_client::WindowData, name: &str, bundle: Option<&str>| {
            bundle.is_some_and(|b| x.bundle_id.as_deref() == Some(b)) || x.app_name.as_deref() == Some(name)
        };
        let entry = |name: String, bundle: Option<String>, pinned: bool| {
            let here = active.and_then(|w| w.windows.iter().find(|x| matches(x, &name, bundle.as_deref())).cloned());
            let elsewhere = self.workspaces.iter().find_map(|w| {
                w.windows.iter().find(|x| matches(x, &name, bundle.as_deref())).map(|x| (w.index, x.clone()))
            });
            let running = here.is_some() || elsewhere.is_some() || bundle.as_deref().is_some_and(is_running);
            AppEntry { name, bundle, here, elsewhere, running, pinned, slot: None }
        };
        // A pinned app being dragged leaves its place, as in the Dock.
        let lifted = self.dragging.as_ref().filter(|d| d.pinned).map(|d| d.bundle.clone());
        let pinned_entries: Vec<AppEntry> = self
            .pinned_apps
            .iter()
            .filter(|a| Some(&a.bundle) != lifted.as_ref())
            .enumerate()
            .map(|(i, a)| AppEntry { slot: Some(i), ..entry(a.name.clone(), Some(a.bundle.clone()), true) })
            .collect();
        let is_pinned = |name: &str, bundle: Option<&str>| {
            self.pinned_apps.iter().any(|a| Some(a.bundle.as_str()) == bundle || a.name == name)
        };
        let mut space_entries: Vec<AppEntry> = Vec::new();
        // Sidestep's own windows here are tiles: listed as themselves below.
        let tiles: Vec<rift_client::WindowData> = active
            .map(|w| w.windows.iter().filter(|x| x.bundle_id.as_deref() == Some(pin::SIDESTEP)).cloned().collect())
            .unwrap_or_default();
        for win in active.map(|w| w.windows.as_slice()).unwrap_or_default() {
            if win.bundle_id.as_deref() == Some(pin::SIDESTEP) {
                continue;
            }
            let name = win.app_name.clone().unwrap_or_else(|| "?".into());
            let helper = win.bundle_id.as_deref().is_some_and(pin::is_system_helper);
            if !helper && !is_pinned(&name, win.bundle_id.as_deref()) && !space_entries.iter().any(|e| e.name == name) {
                space_entries.push(entry(name, win.bundle_id.clone(), false));
            }
        }
        // Running with no windows: shown only in the space it was last used in.
        let active_index = active.map(|w| w.index).unwrap_or(0);
        for (name, bundle) in items::windowless(&running, &self.workspaces) {
            if !is_pinned(&name, Some(&bundle)) && !pin::is_system_helper(&bundle) && self.last_space.here(&bundle, active_index) {
                space_entries.push(entry(name, Some(bundle), false));
            }
        }
        // Unpinned apps in the order kept by dragging; one being dragged
        // leaves its place.
        // Apps and tiles share one order.
        let mut space_items: Vec<SpaceItem> =
            space_entries.into_iter().map(SpaceItem::App).chain(tiles.into_iter().map(SpaceItem::Tile)).collect();
        let keys: Vec<Option<String>> = space_items.iter().map(SpaceItem::key).collect();
        let mut indexed: Vec<(Option<String>, SpaceItem)> = keys.into_iter().zip(space_items.drain(..)).collect();
        order::sort(&mut indexed, |(k, _)| k.as_deref(), &self.space_order);
        let lifted_here = self.dragging.as_ref().filter(|d| !d.pinned).map(|d| d.bundle.clone());
        indexed.retain(|(k, _)| k.is_none() || *k != lifted_here);
        self.space_shown = indexed.iter().filter_map(|(k, _)| k.clone()).collect();
        let space_items: Vec<SpaceItem> = indexed.into_iter().map(|(_, item)| item).collect();
        // Plugins that take an app's place in the rail, told their size.
        let (size, col) = if self.wide && !expanded { ("tile", WIDE) } else { ("icon", RAIL) };
        let tile_w = col - (RAIL - TILE);
        let space_apps = space_items.iter().filter_map(|i| match i {
            SpaceItem::App(e) => Some(e),
            SpaceItem::Tile(_) => None,
        });
        for e in pinned_entries.iter().chain(space_apps) {
            let Some(bundle) = e.bundle.clone() else { continue };
            let Some(plugin) = mods::for_app(&bundle, &e.name, mods::Place::Rail) else {
                self.rail_views.remove(&bundle);
                continue;
            };
            let props = serde_json::json!({"place": "rail", "size": size, "width": tile_w, "height": TILE, "app": bundle, "name": e.name});
            // Keyed by the mod too: a route changed to another mod loads that one.
            let key = format!("rail:{bundle}:{plugin}");
            if !self.mods.set_props(&key, props.clone(), cx) || !self.rail_views.contains_key(&bundle) || self.rail_mod.get(&bundle) != Some(&plugin) {
                self.rail_mod.insert(bundle.clone(), plugin.clone());
                let loaded = self.mods.load(&plugin, &key, props, window, cx);
                if let Err(err) = &loaded {
                    eprintln!("sidestep: plugin {plugin} for {bundle}: {err}");
                }
                self.rail_views.insert(bundle, loaded);
            }
        }
        let pinned_rows: Vec<_> = pinned_entries.into_iter().map(|e| self.app_row(e, expanded, cx)).collect();
        let has_pinned = !pinned_rows.is_empty();
        let space_rows: Vec<_> = space_items
            .into_iter()
            .map(|item| match item {
                SpaceItem::App(e) => self.app_row(e, expanded, cx),
                SpaceItem::Tile(w) => self.tile_row(w, expanded, cx),
            })
            .collect();

        // Signals: a count badge collapsed, the list expanded.
        let shown = self.shown_signals();
        let high = shown.iter().any(|s| s.urgency == "high");
        // An inbox icon like the other rows, with a small count pill on its
        // corner when anything is waiting.
        let badge = div()
            .relative()
            .size_7()
            .flex()
            .items_center()
            .justify_center()
            .child(assets::icon("inbox").size_4().text_color(if shown.is_empty() { p().dim } else { p().fg }))
            .when(!shown.is_empty(), |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(-1.))
                        .right(px(-3.))
                        .h(px(14.))
                        .min_w(px(14.))
                        .px(px(3.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.))
                        .font_weight(FontWeight::BOLD)
                        .bg(rgb(if high { HIGH } else { NORMAL }))
                        .text_color(rgb(INK))
                        .child(shown.len().to_string()),
                )
            });
        let mut signal_rows: Vec<gpui::AnyElement> = {
            shown
                .iter()
                .map(|sig| {
                    let first = sig.actions.first().cloned();
                    let (snooze, dismiss) = ((*sig).clone(), (*sig).clone());
                    let dot = match sig.urgency.as_str() {
                        "high" => Hsla::from(rgb(HIGH)),
                        "low" => p().dim,
                        _ => rgb(NORMAL).into(),
                    };
                    let (source_icon, source_label) = source_style(&sig.source);
                    let button = |id: String, name: &'static str| {
                        div()
                            .id(SharedString::from(id))
                            .size_6()
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(p().border))
                            .child(assets::icon(name).size_3p5().text_color(p().muted))
                    };
                    let group = SharedString::from(format!("sig-{}", sig.name));
                    div()
                        .id(group.clone())
                        .group(group.clone())
                        .mx_2()
                        .mb_1p5()
                        .p_2p5()
                        .rounded_lg()
                        .bg(raised())
                        .border_1()
                        .border_color(p().border)
                        .hover(|s| s.border_color(p().muted))
                        .flex()
                        .gap_2p5()
                        .on_click(move |_, _, _| {
                            if let Some(a) = &first {
                                act(a)
                            }
                        })
                        // Source icon, with the urgency as a small dot on its corner.
                        .child(
                            div()
                                .relative()
                                .flex_none()
                                .size_7()
                                .rounded_md()
                                .bg(p().rail)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(assets::icon(source_icon).size_4().text_color(p().fg))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(-2.))
                                        .right(px(-2.))
                                        .size_2p5()
                                        .rounded_full()
                                        .border_2()
                                        .border_color(raised())
                                        .bg(dot),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .text_color(p().dim)
                                        .child(div().flex_1().truncate().child(source_label))
                                        .child(age(&sig.updated)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p().fg)
                                        .line_clamp(2)
                                        .child(sig.title.clone()),
                                )
                                .when_some(sig.detail.clone(), |el, d| {
                                    el.child(div().text_xs().text_color(p().muted).line_clamp(2).child(d))
                                })
                                // Snooze and dismiss appear on hover.
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_1()
                                        .h_6()
                                        .opacity(0.)
                                        .group_hover(group.clone(), |s| s.opacity(1.))
                                        .child(button(format!("snooze-{}", sig.name), "alarm-clock").on_click(
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                signals::snooze(&snooze, Duration::from_secs(3600))
                                            },
                                        ))
                                        .child(button(format!("dismiss-{}", sig.name), "check").on_click(
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                signals::dismiss(&dismiss)
                                            },
                                        )),
                                ),
                        )
                        .into_any_element()
                })
                .collect()
        };

        // The popover beside the rail, anchored to the hovered row.
        // The rail sits on its edge; popovers open beside it, toward the
        // screen's middle (above it, on the bottom).
        let win = window.viewport_size();
        let (win_w, win_h) = (win.width.as_f32(), win.height.as_f32());
        let (rail_x, rail_y, rail_w, rail_h) = self.rect(win);
        let at_bottom = self.at_bottom;
        let popover_left = if at_bottom {
            (self.popover_y + self.popover_row_h / 2. - POPOVER / 2.).clamp(8., (win_w - POPOVER - 8.).max(8.))
        } else if self.right {
            rail_x - POPOVER_GAP - POPOVER
        } else {
            rail_x + rail_w + POPOVER_GAP
        };
        let card_top: Cell<Option<f32>> = Cell::new(None);
        let popover = self.popover.clone().map(|pop| -> gpui::AnyElement {
            let (title, hint): (String, Option<String>) = match &pop {
                Pop::Settings => ("Settings".into(), None),
                Pop::Tag { title, hint, .. } => (title.clone(), hint.clone()),
                Pop::Herdr => {
                    let n = self.agents.iter().filter(|a| a.is_agent).count();
                    let hint = if n == 0 { format!("{} terminals", self.agents.len()) } else { format!("{n} {}", if n == 1 { "agent" } else { "agents" }) };
                    ("Herdr".into(), Some(hint))
                }
                Pop::Menu { name, .. } => (name.clone(), None),
                Pop::TileMenu { title, .. } => (title.clone(), None),
                Pop::App { name, bundle } => {
                    let tabs = bundle.as_ref().and_then(|b| self.tabs.get(b));
                    let hint = match tabs {
                        Some(t) => format!("{} tabs", t.len()),
                        None if bundle.as_deref().is_some_and(tabs::is_browser) => "…".into(),
                        None => {
                            let n = self.workspaces.iter().flat_map(|w| &w.windows).filter(|x| x.app_name.as_deref() == Some(name)).count();
                            format!("{n} {}", if n == 1 { "window" } else { "windows" })
                        }
                    };
                    // A widget says what matters itself; a count would be noise.
                    let has_widget = self.widget_for(name, bundle.as_deref()).0.is_some();
                    (name.clone(), Some(hint).filter(|_| !has_widget))
                }
                Pop::Signals => ("Signals".into(), Some(shown.len().to_string()).filter(|_| !shown.is_empty())),
            };
            // A previewed window's own title follows the app's name
            // ("Messages · Alex"), unless it only repeats it.
            let window_title = match &pop {
                Pop::App { name, bundle } => self
                    .widget_for(name, bundle.as_deref())
                    .1
                    .map(|t| t.title.trim().to_string())
                    .filter(|t| !t.is_empty() && t != name),
                _ => None,
            };
            // Clicking the title does what clicking the icon does.
            let open = self.open_action(&pop);
            let header = div()
                .id("popover-title")
                .when(open.is_some(), |el| el.hover(|s| s.bg(raised())))
                .when_some(open, |el, open| el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&open, cx))))
                .flex()
                .items_center()
                .gap_3()
                .h_8()
                .px_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .gap_1()
                        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(title))
                        .when_some(window_title, |el, w| {
                            el.child(div().flex_none().text_color(p().dim).child("·"))
                                .child(div().min_w_0().truncate().text_color(p().muted).child(w))
                        }),
                )
                .when_some(hint, |el, h| el.child(div().text_xs().text_color(p().muted).child(h)));
            let body: Vec<gpui::AnyElement> = match pop {
                Pop::Settings => items::settings(self.pinned, self.wide, !self.right, &mods::launchable()).into_iter().map(|i| self.item_row(i, cx)).collect(),
                Pop::Tag { .. } => Vec::new(),
                Pop::Herdr => {
                    // A line between the agents and the plain terminals.
                    let split = self.agents.iter().position(|a| !a.is_agent).filter(|&i| i > 0);
                    // herdr's Asks panel first, when installed.
                    let mut rows: Vec<gpui::AnyElement> = match widget {
                        Some(Ok(view)) => vec![div().px_2().pb_1().child(view).into_any_element()],
                        Some(Err(e)) => vec![div().px_3().py_1().text_xs().text_color(p().dim).child(e).into_any_element()],
                        None => Vec::new(),
                    };
                    for (i, item) in items::agents(&self.agents).into_iter().enumerate() {
                        if Some(i) == split {
                            rows.push(div().mx_3().my_1().h(px(1.)).bg(p().border).into_any_element());
                        }
                        rows.push(self.item_row(item, cx));
                    }
                    rows
                }
                Pop::TileMenu { pid, .. } => items::tile_menu(pid).into_iter().map(|i| self.item_row(i, cx)).collect(),
                Pop::Menu { name, bundle, pinned, running } => {
                    let pid = self.workspaces.iter().flat_map(|w| &w.windows).find(|x| x.bundle_id.as_deref() == Some(bundle.as_str())).map(|x| x.id.pid);
                    let windows = items::windows(&name, &self.workspaces, &self.spaces, pid.and_then(pin::front_window_of));
                    // Only a plugin of its own can be a tile (not the window picture).
                    let tile = mods::for_app(&bundle, &name, mods::Place::Popover).filter(|p| p != mods::WINDOW);
                    // Its windows in this space can move to the others.
                    let active = self.workspaces.iter().find(|w| w.is_active);
                    let moves = items::Moves {
                        spaces: self
                            .workspaces
                            .iter()
                            .filter(|w| !w.is_active)
                            .map(|w| (w.index, self.spaces.get(w.index).map(|s| s.name.clone()).unwrap_or_else(|| w.name.clone())))
                            .collect(),
                        windows: active
                            .map(|w| w.windows.iter().filter(|x| x.bundle_id.as_deref() == Some(bundle.as_str())).filter_map(|x| x.window_server_id).collect())
                            .unwrap_or_default(),
                        all: self.spaces.iter().enumerate().map(|(i, s)| (i, s.name.clone())).collect(),
                        assigned: self.spaces.iter().position(|s| s.apps.contains(&bundle)),
                    };
                    items::app_menu(&name, &bundle, windows, pinned, running, tile, moves).into_iter().map(|i| self.item_row(i, cx)).collect()
                }
                Pop::App { name, bundle } => {
                    let mut rows: Vec<gpui::AnyElement> = match widget {
                        // Clicking a widget's empty space does what the title does.
                        Some(Ok(view)) => vec![div()
                            .id("popover-widget")
                            // The mod's own box, as its surface says.
                            .when_some(widget_surface, |el, s| {
                                el.mx_2()
                                    .my_1()
                                    .overflow_hidden()
                                    .rounded(px(s.radius))
                                    .bg(p().column.opacity(s.tint))
                                    .when(s.edge, |el| el.border_1().border_color(p().border))
                                    .when(s.shadow, |el| el.shadow_sm())
                            })
                            .when_some(self.open_action(&Pop::App { name: name.clone(), bundle: bundle.clone() }), |el, open| {
                                el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&open, cx)))
                            })
                            .child(view)
                            .into_any_element()],
                        Some(Err(e)) => vec![div().px_3().py_1().text_xs().text_color(p().dim).child(e).into_any_element()],
                        None => Vec::new(),
                    };
                    // The previewed window needs no row: the picture and the title
                    // open it. Other windows stay listed.
                    let previewed = self.widget_for(&name, bundle.as_deref()).1.map(|t| t.id);
                    let items: Vec<_> = self
                        .app_items(&name, bundle.as_deref())
                        .into_iter()
                        .filter(|i| !matches!(i.main_action(), Some(items::Do::FocusWindow { server_id: Some(id), .. }) if Some(*id) == previewed))
                        .collect();
                    // An app's own widget with one window: the title opens it.
                    let items = if previewed.is_none() && !rows.is_empty() && items.len() <= 1 { Vec::new() } else { items };
                    rows.extend(items.into_iter().map(|i| self.item_row(i, cx)));
                    rows
                }
                Pop::Signals if signal_rows.is_empty() => vec![
                    div().px_3().pb_1().text_xs().text_color(p().muted).child("Nothing needs you").into_any_element(),
                ],
                Pop::Signals => std::mem::take(&mut signal_rows),
            };
            let bounds = self.popover_bounds.clone();
            // Level with the hovered row, moved up only as far as it needs to
            // fit (its height is from the last frame).
            let height = win_h;
            let card_h = self.popover_bounds.get().map(|b| b.size.height.as_f32()).unwrap_or(0.);
            // On the bottom, it grows up from just above the rail.
            let max_h = if at_bottom { POPOVER_MAX.min(rail_y - POPOVER_GAP - 8.) } else { POPOVER_MAX.min(height - 16.) };
            let top = if at_bottom {
                rail_y - POPOVER_GAP - card_h
            } else {
                (self.popover_y + (self.popover_row_h - 32.) / 2. - 4.).min(height - card_h - 8.).max(8.)
            };
            card_top.set(Some(top));
            // On Liquid Glass the card itself is clear; without it, solid.
            let fill = if pop_glass { glass_tint(p().column, pop_surface) } else { p().column };
            div()
                .id("popover")
                .absolute()
                .left(px(popover_left))
                .when(at_bottom, |el| el.bottom(px(win_h - rail_y + POPOVER_GAP)))
                .when(!at_bottom, |el| el.top(px(top)))
                .w(px(POPOVER))
                .max_h(px(max_h))
                .flex()
                .flex_col()
                .py_1()
                .rounded(px(pop_surface.radius))
                .bg(fill)
                // A bright edge on glass, the palette's border without it.
                .when(pop_surface.edge, |el| el.border_1().border_color(if pop_glass { glass_edge() } else { p().border }))
                .when(pop_surface.shadow, |el| el.shadow(glass_shadow()))
                .text_color(p().fg)
                .text_sm()
                .child(header)
                .child(div().id("popover-body").flex_1().min_h_0().overflow_y_scroll().children(body))
                // Records where the popover was drawn, for the glass and the
                // pointer loop; a change redraws once so the glass follows.
                .child(
                    gpui::canvas(
                        move |b, window, _| {
                            if bounds.get() != Some(b) {
                                bounds.set(Some(b));
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                )
                .into_any_element()
        });
        let _ = (&badge, shown.len());
        let status = self.wm_status.clone().or_else(|| self.signals_error.clone());
        // Liquid Glass behind the rail and any open popover (its bounds come from
        // the last frame; ask for one more frame until they're known).
        // Blur under the rail, and under the column at a fixed spot when one
        // is open (shown or hidden, never resized).
        let (rb, cb) = (self.look.rail.blur as f64, self.look.column.blur as f64);
        let rt = self.look.rail.tint;
        let tab = self.popover.is_some().then(|| (self.popover_y as f64, self.popover_row_h as f64));
        let glass = vec![[rail_x as f64, rail_y as f64, rail_w as f64, rail_h as f64, rb, rail_surface.radius as f64]];
        let _ = (tab, cb);
        // Liquid Glass behind the popover, placed where the card is drawn this
        // frame. Its height is from the last frame, so if the card was
        // elsewhere or another size then, draw once more to settle.
        let popover_glass = match (card_top.get(), self.popover_bounds.get()) {
            (Some(top), Some(b)) => {
                if (b.origin.y.as_f32() - top).abs() > 0.5 {
                    window.request_animation_frame();
                }
                Some([
                    popover_left as f64,
                    top as f64,
                    POPOVER as f64,
                    b.size.height.as_f32() as f64,
                    pop_surface.radius as f64,
                ]).filter(|_| pop_glass)
            }
            (Some(_), None) => {
                window.request_animation_frame();
                None
            }
            _ => None,
        };
        pin::set_popover_glass(window, popover_glass);
        // On Liquid Glass the rail is glass, as the popovers are, with nothing
        // painted over it; without it, look.toml's blur and tint.
        let rail_radius = rail_surface.radius;
        let rail_bg = if rail_glass {
            pin::set_rail_glass(window, Some([rail_x as f64, rail_y as f64, rail_w as f64, rail_h as f64, rail_radius as f64]));
            pin::set_glass(window, &[]);
            // Rounded itself: GPUI clips children to the rail's rectangle,
            // not to its rounded corners.
            vec![div().absolute().top_0().left_0().size_full().rounded(px(rail_radius)).bg(glass_tint(p().rail, rail_surface)).into_any_element()]
        } else if liquid {
            // Glass available but the rail's surface is solid.
            pin::set_rail_glass(window, None);
            pin::set_glass(window, &[]);
            vec![div().absolute().top_0().left_0().size_full().rounded(px(rail_radius)).bg(p().rail).into_any_element()]
        } else {
            pin::set_glass(window, &glass);
            vec![div().absolute().top_0().left_0().size_full().rounded(px(rail_radius)).bg(p().rail.opacity(rt)).into_any_element()]
        };
        // What the rail holds. On a side: apps top down, the spaces and the
        // gear at the bottom. On the bottom: apps left to right, then the
        // spaces and the gear. Either way the apps scroll when the rail is
        // shorter than they need.
        let body: gpui::AnyElement = if at_bottom {
            let line = || div().flex_none().w(px(1.)).h(px(TILE - 12.)).mx(px(4.)).bg(p().border);
            let show_pinned = !pinned_rows.is_empty() || self.dragging.is_some();
            let show_space = !space_rows.is_empty() || self.dragging.is_some();
            let pinned_rows: Vec<gpui::AnyElement> = pinned_rows.into_iter().map(|r| r.into_any_element()).collect();
            let space_rows: Vec<gpui::AnyElement> = space_rows.into_iter().map(|r| r.into_any_element()).collect();
            let pinned_group = show_pinned.then(|| self.drop_group(Group::Pinned, pinned_rows, cx));
            let space_group = show_space.then(|| self.drop_group(Group::Space, space_rows, cx));
            let strip = self.bottom(workspaces, false, cx);
            let pinned_size = self.pinned_size;
            let pinned_divider = (has_pinned && space_group.is_some()).then(|| self.divider(true, line().into_any_element()));
            let spaces_divider = self.divider(false, line().into_any_element());
            div()
                .size_full()
                .flex()
                .items_center()
                .px(px((RAIL - TILE) / 2.))
                // Pinned apps, this space's apps and the spaces each scroll
                // on their own; the lines between them drag to resize.
                .when_some(pinned_group, |el, group| {
                    el.child(
                        div()
                            .id("pinned-scroll")
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .overflow_x_scroll()
                            .when_some(pinned_size, |el, w| el.w(px(w)).flex_none())
                            .child(group),
                    )
                })
                .children(pinned_divider)
                .child(
                    div()
                        .id("apps")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .overflow_x_scroll()
                        .track_scroll(&self.apps_scroll)
                        .children(space_group),
                )
                .child(spaces_divider)
                .child(strip)
                .into_any_element()
        } else {
            let line_w = rail_width(expanded, self.wide);
            let show_pinned = !pinned_rows.is_empty() || self.dragging.is_some();
            let show_space = !space_rows.is_empty() || self.dragging.is_some();
            let pinned_rows: Vec<gpui::AnyElement> = pinned_rows.into_iter().map(|r| r.into_any_element()).collect();
            let space_rows: Vec<gpui::AnyElement> = space_rows.into_iter().map(|r| r.into_any_element()).collect();
            let pinned_scroll = show_pinned.then(|| {
                div()
                    .id("pinned-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .when_some(self.pinned_size, |el, h| el.h(px(h)).flex_none())
                    .child(self.drop_group(Group::Pinned, pinned_rows, cx))
            });
            let space_group = show_space.then(|| self.drop_group(Group::Space, space_rows, cx));
            // A line after the pinned apps: the apps below belong to this
            // space. None when they lead.
            let pinned_divider = (has_pinned && space_group.is_some()).then(|| self.divider(true, group_line_in(line_w).into_any_element()));
            // Wide stacks no spaces (they're a row), so that line is fixed.
            let spaces_divider = if expanded {
                div().id("divider-spaces").child(group_line_in(line_w))
            } else {
                self.divider(false, group_line_in(line_w).into_any_element())
            };
            div()
            .w(px(EXPANDED))
            .h_full()
            .flex()
            .flex_col()
            // Spaces start at the top; their heading only shows with labels.
            .child(div().h_1p5())
            // Pinned apps, this space's apps and the spaces each scroll on
            // their own; the lines between them drag to resize.
            .when_some(pinned_scroll, |el, s| el.child(s))
            .children(pinned_divider)
            .child(
                div()
                    .id("apps")
                    .flex_1()
                    // Allowed to shrink below its rows, so a short rail
                    // scrolls them.
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.apps_scroll)
                    .children(space_group),
            )
            // At the bottom: the spaces, then Preferences. With labels, side
            // by side (swipe left or right); without, stacked (swipe up or
            // down), the gear after a line.
            .child(spaces_divider)
            .child(self.bottom(workspaces, expanded, cx))
            .when_some(status, |el, s| {
                el.child(div().px_4().py_2().text_xs().text_color(p().dim).when(!expanded, |el| el.opacity(0.)).child(s))
            })
            .child(div().h_3())
            .into_any_element()
        };
        div().size_full().relative().children(popover).child(
        div()
            .id("rail")
            .absolute()
            .top(px(rail_y))
            .left(px(rail_x))
            // A divider dragged: the section before it (pinned apps) or after
            // it (spaces) grows or shrinks, by rows' worth, down to one row
            // and up to all of them.
            .on_drag_move::<ResizeSection>(cx.listener(move |rail, e: &gpui::DragMoveEvent<ResizeSection>, _, cx| {
                let pinned = e.drag(cx).pinned;
                let a = if rail.at_bottom { e.event.position.x.as_f32() } else { e.event.position.y.as_f32() };
                let pitch = rail.pitch();
                let count = if pinned { rail.pinned_apps.len() } else { rail.workspaces.len() };
                let natural = pitch * count.max(1) as f32;
                let current = (if pinned { rail.pinned_size } else { rail.spaces_size }).unwrap_or(natural).min(natural);
                let (from, start) = *rail.section_from.get_or_insert((a, current));
                let want = if pinned { start + (a - from) } else { start - (a - from) };
                let size = if want >= natural - 1. { None } else { Some(want.max(pitch).round()) };
                let (field, key) = if pinned { (&mut rail.pinned_size, "pinned_size") } else { (&mut rail.spaces_size, "spaces_size") };
                if *field != size {
                    *field = size;
                    settings::set("rail", key, size.map_or(serde_json::Value::Null, |v| serde_json::Value::from(v as f64)));
                    cx.notify();
                }
            }))
            // An end dragged: the rail's length, from the end(s) it's free
            // to grow from.
            .on_drag_move::<ResizeLength>(cx.listener(move |rail, e: &gpui::DragMoveEvent<ResizeLength>, window, cx| {
                let end = e.drag(cx).end;
                let win = window.viewport_size();
                let (x, y, w, h) = rail.rect(win);
                let (a, start, len, avail) = if rail.at_bottom {
                    (e.event.position.x.as_f32(), x, w, win.width.as_f32() - 2. * rail.margin)
                } else {
                    (e.event.position.y.as_f32(), y, h, win.height.as_f32() - 2. * rail.margin)
                };
                let middle = start + len / 2.;
                let want = match (rail.anchor, end) {
                    (items::Anchor::Start, true) => a - start,
                    (items::Anchor::End, false) => start + len - a,
                    (items::Anchor::Center, true) => 2. * (a - middle),
                    (items::Anchor::Center, false) => 2. * (middle - a),
                    _ => return,
                };
                let length = if want >= avail - 2. { None } else { Some(want.max(MIN_LENGTH).round()) };
                if length != rail.length {
                    rail.run(&items::Do::SetLength(length), cx);
                }
            }))
            // The inner edge dragged: past RESIZE_STEP outward goes wide,
            // inward goes narrow. Measured from where the drag started.
            .on_drag_move::<ResizeRail>(cx.listener(move |rail, e: &gpui::DragMoveEvent<ResizeRail>, _, cx| {
                let x = e.event.position.x.as_f32();
                let from = *rail.resize_from.get_or_insert(x);
                // Outward is toward the screen's middle.
                let outward = if rail.right { from - x } else { x - from };
                let to = if outward > RESIZE_STEP && !rail.pinned {
                    Some(items::RailWidth::Wide)
                } else if outward < -RESIZE_STEP && rail.pinned {
                    Some(items::RailWidth::Narrow)
                } else {
                    None
                };
                if let Some(width) = to {
                    rail.resize_from = Some(x);
                    rail.run(&items::Do::SetRailWidth(width), cx);
                }
            }))
            // A dragged app outside the rail: letting go removes a pinned one.
            .on_drag_move::<DragApp>(cx.listener(move |rail, e: &gpui::DragMoveEvent<DragApp>, window, cx| {
                let (rail_x, rail_y, rail_w, _) = rail.rect(window.viewport_size());
                // Past the rail's inner edge, toward the screen's middle.
                let (x, y) = (e.event.position.x.as_f32(), e.event.position.y.as_f32());
                let out = if rail.at_bottom {
                    y < rail_y - 24.
                } else if rail.right {
                    x < rail_x - 24.
                } else {
                    x > rail_x + rail_w + 24.
                };
                if rail.popover.is_some() {
                    rail.close_popover();
                    cx.notify();
                }
                if DRAG_OUT.swap(out, std::sync::atomic::Ordering::Relaxed) != out {
                    window.refresh();
                }
                let app = e.drag(cx).clone();
                // Over a group of apps: which gap the pointer is nearest.
                let pos = e.event.position;
                let at_bottom = rail.at_bottom;
                let gap = |b: Option<Bounds<Pixels>>, shown: usize| {
                    b.and_then(|b| {
                        if at_bottom {
                            // Along the bottom rail: by x, a row every RAIL points.
                            let (left, right) = (b.origin.x.as_f32(), b.origin.x.as_f32() + b.size.width.as_f32());
                            let over = (rail_y..rail_y + RAIL).contains(&pos.y.as_f32()) && (left - 18.0..right + 18.0).contains(&pos.x.as_f32());
                            return over.then(|| (((pos.x.as_f32() - left) / RAIL).round().max(0.) as usize).min(shown));
                        }
                        let (top, bottom) = (b.origin.y.as_f32(), b.origin.y.as_f32() + b.size.height.as_f32());
                        let over = (rail_x..rail_x + rail_w).contains(&pos.x.as_f32()) && (top - 18.0..bottom + 18.0).contains(&pos.y.as_f32());
                        over.then(|| (((pos.y.as_f32() - top) / ROW_H).round().max(0.) as usize).min(shown))
                    })
                };
                let pinned_shown = rail.pinned_apps.iter().filter(|a| a.bundle != app.bundle).count();
                let space_shown = rail.space_shown.iter().filter(|b| **b != app.bundle).count();
                let at = gap(rail.pinned_box.get(), pinned_shown)
                    .map(|i| (Group::Pinned, i))
                    .or_else(|| gap(rail.space_box.get(), space_shown).map(|i| (Group::Space, i)));
                let lifted = rail.dragging.is_none();
                if at != rail.drop_at || lifted {
                    rail.drop_at = at;
                    cx.notify();
                }
                rail.dragging = Some(app);
            }))
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|rail, _, _, cx| {
                    rail.drop_at = None;
                    rail.section_from = None;
                    cx.notify();
                    if let Some(app) = rail.dragging.take()
                        && app.pinned
                        && DRAG_OUT.swap(false, std::sync::atomic::Ordering::Relaxed)
                    {
                        rail.run(&items::Do::Unpin(app.bundle), cx);
                    }
                }),
            )
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|rail, _, _, cx| {
                    // Let go anywhere else: the app goes back to its place.
                    if rail.dragging.take().is_some() || rail.drop_at.take().is_some() {
                        cx.notify();
                    }
                    rail.resize_from = None;
                    rail.section_from = None;
                    DRAG_OUT.store(false, std::sync::atomic::Ordering::Relaxed);
                }),
            )
            .h(px(rail_h))
            .w(px(rail_w))
            .overflow_hidden()
            .relative()
            // A card of its own, rounded on every corner now that popovers
            // float beside it.
            .rounded(px(rail_radius))
            .children(rail_bg)
            // A bright edge on glass, the palette's border without it.
            .when(rail_surface.edge, |el| el.border_1().border_color(if rail_glass { glass_edge() } else { p().border }))
            .when(rail_surface.shadow, |el| el.shadow(glass_shadow()))
            .text_color(p().fg)
            .text_sm()
            .child(body)
            // The edge facing the screen's middle: drag it to switch width.
            // Last, so it's on top of the rows (later children get the mouse
            // first) and a press there resizes rather than dragging an app.
            .when(!at_bottom && self.anchor != items::Anchor::Start, |el| el.child(length_handle(false, false)))
            .when(!at_bottom && self.anchor != items::Anchor::End, |el| el.child(length_handle(false, true)))
            .when(at_bottom && self.anchor != items::Anchor::Start, |el| el.child(length_handle(true, false)))
            .when(at_bottom && self.anchor != items::Anchor::End, |el| el.child(length_handle(true, true)))
            .when(!at_bottom, |el| el.child(
                div()
                    .id("rail-resize")
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(px(6.))
                    .when(self.right, |el| el.left_0())
                    .when(!self.right, |el| el.right_0())
                    .cursor(gpui::CursorStyle::ResizeLeftRight)
                    .on_drag(ResizeRail, |_, _, _, cx| cx.new(|_| ResizeRail)),
            ))
            )
    }
}

/// A handle on one end of the rail that drags its length: the top or
/// bottom end on a side, the left or right end on the bottom.
fn length_handle(bottom: bool, end: bool) -> impl IntoElement {
    let id = if end { "rail-length-end" } else { "rail-length-start" };
    div()
        .id(id)
        .absolute()
        .when(bottom, |el| el.top_0().h_full().w(px(6.)).cursor(gpui::CursorStyle::ResizeLeftRight))
        .when(!bottom, |el| el.left_0().w_full().h(px(6.)).cursor(gpui::CursorStyle::ResizeUpDown))
        .when(bottom && end, |el| el.right_0())
        .when(bottom && !end, |el| el.left_0())
        .when(!bottom && end, |el| el.bottom_0())
        .when(!bottom && !end, |el| el.top_0())
        .on_drag(ResizeLength { end }, |d, _, _, cx| cx.new(|_| ResizeLength { end: d.end }))
}

/// Picks the palette for the window's current appearance.
pub(crate) fn follow_appearance(window: &gpui::Window) {
    use gpui::WindowAppearance::*;
    palette::set_dark(matches!(window.appearance(), Dark | VibrantDark));
}

/// Sidestep was called marmot: move its settings folder over once.
fn move_old_config() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let (old, new) = (home.join(".config/marmot"), home.join(".config/sidestep"));
    if old.is_dir() && !new.exists() {
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("sidestep: cannot move {} to {}: {e}", old.display(), new.display());
        }
    }
    // Mod storage moved to Application Support when widgets became mods.
    let (old, new) = (home.join(".config/sidestep/widgets"), mods::support().join("storage"));
    if old.is_dir() && !new.exists() {
        let _ = std::fs::create_dir_all(mods::support());
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("sidestep: cannot move {} to {}: {e}", old.display(), new.display());
        }
    }
}

fn main() {
    // Rift's crash-recovery helper re-runs this executable.
    rift_wm::embed::handle_recovery_arg();
    // `Sidestep --tile <plugin>`: the plugin alone in an ordinary window,
    // for Rift to tile among app windows (no rail, no second Rift).
    if let [_, flag, plugin, ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && flag == "--tile"
    {
        tile::run(plugin.clone());
        return;
    }
    move_old_config();
    // The rail's settings moved from state.json to settings.json (spec 0.2).
    settings::migrate();
    // The built-in mods, copied into your mods folder to work on there.
    mods::seed();
    // `sidestep --tabs <bundle id>`: print a browser's tabs and how long reading took.
    let args: Vec<String> = std::env::args().collect();
    // `sidestep --agents`: print the first agent lists herdr-core gives.
    if args.get(1).map(String::as_str) == Some("--agents") {
        let rx = agents::watch();
        for _ in 0..2 {
            match rx.recv_blocking() {
                Ok(list) => println!("{} agents: {:?}", list.len(), list.iter().map(|a| (&a.terminal, &a.name, &a.folder)).collect::<Vec<_>>()),
                Err(e) => println!("closed: {e}"),
            }
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--tabs") {
        let bundle = args.get(2).map(String::as_str).unwrap_or("com.apple.Safari");
        let start = std::time::Instant::now();
        match tabs::list(bundle) {
            Ok(list) => {
                let active = list.iter().filter(|t| t.active).count();
                println!("{} tabs ({active} active) in {:?}", list.len(), start.elapsed());
                for t in list.iter().take(3) {
                    println!("  [{}:{}] {} — {}", t.window, t.index, t.title, t.url);
                }
            }
            Err(e) => println!("error: {e}"),
        }
        return;
    }
    gpui_platform::application().with_assets(assets::Assets).run(|cx: &mut App| {
        let spaces = spaces::load();
        if let Err(e) = spaces::sync_rift_config(&spaces) {
            eprintln!("sidestep: cannot update Rift's config: {e}");
        }
        spaces::ensure_tile_rule();
        let screen = cx
            .primary_display()
            .map(|d| d.visible_bounds())
            .unwrap_or_else(|| Bounds::new(gpui::point(px(0.), px(25.)), size(px(1440.), px(875.))));
        // Pinned unless set otherwise: on big screens (a desktop display) the
        // room is there; on a laptop the rail starts collapsed.
        let pinned = settings::get("rail", "wide").and_then(|v| v.as_bool()).unwrap_or(screen.size.width > px(2000.));
        // No room kept for a rail that's switched off.
        let hidden = saved_hidden();
        rail_gaps(saved_side(), pinned, saved_margin(), hidden);
        let wm_started = wm::start();
        if let Err(e) = &wm_started {
            eprintln!("sidestep: window engine not started: {e}");
        }
        let height = screen.size.height;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(screen.origin, size(px(SIDE_WINDOW), height)))),
            window_background: gpui::WindowBackgroundAppearance::Transparent,
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            focus: false,
            ..Default::default()
        };
        let handle = cx
            .open_window(options, |window, cx| {
                follow_appearance(window);
                cx.new(|cx| {
                    // Repaint in the other palette when the system switches.
                    cx.observe_window_appearance(window, |_, window, cx| {
                        follow_appearance(window);
                        mods::apply_theme(cx);
                        cx.refresh_windows();
                        cx.notify();
                    })
                    .detach();
                    Rail::new(wm_started, spaces, pinned, height, cx)
                })
            })
            .expect("cannot open the sidestep rail");
        let _ = handle.update(cx, |_, window, _| pin::always_on_top(window));
        // Close the gap macOS leaves under the menu bar: start where the menu
        // bar ends, not where the usable area does.
        let menu_bar = cx.primary_display().map(|d| (d.visible_bounds().origin.y - d.bounds().origin.y).as_f32() as f64 - 1.).unwrap_or(0.);
        // Placed on its edge (up to the menu bar, or along the bottom) as it
        // first draws.
        let _ = menu_bar;
        // The window is wider than what it draws. Outside the drawn rail it must
        // let clicks through, but a click-through window gets no mouse events,
        // so hover is tracked here: about 30 checks a second, a few
        // microseconds each, nothing redrawn unless the state changes.
        let left = screen.origin.x.as_f32() as f64;
        let top = screen.origin.y.as_f32() as f64;
        let full_height = cx.primary_display().map(|d| d.bounds().size.height.as_f32() as f64).unwrap_or(900.);
        cx.spawn(async move |cx| {
            let mut tick: u32 = 0;
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                tick += 1;
                let check = tick % 30 == 0;
                let ok = handle.update(cx, |rail, window, cx| {
                    // About once a second: settings.json edited?
                    if check && settings::changed() {
                        rail.reload_settings(cx);
                    }
                    // In window points, from where the window is now (it moves
                    // when the rail changes sides).
                    let _ = (left, top);
                    let origin = window.bounds().origin;
                    let x = (pin::mouse_x() - origin.x.as_f32() as f64) as f32;
                    let y = (pin::mouse_y_from_top(full_height) - origin.y.as_f32() as f64) as f32;
                    let (rail_x, rail_y, rail_w, rail_h) = rail.rect(window.viewport_size());
                    let in_rail = (rail_x..rail_x + rail_w).contains(&x) && (rail_y..rail_y + rail_h).contains(&y);
                    // The popover, widened back to the rail and a little up and
                    // down, so a diagonal move toward it doesn't close it.
                    let in_popover = rail.popover.is_some()
                        && rail.popover_bounds.get().is_some_and(|b| {
                            let (bx, by, bw, bh) = (b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32());
                            if rail.at_bottom {
                                // Above the rail, down to it.
                                return (bx - 48.0..bx + bw + 48.0).contains(&x) && (by..rail_y + 1.0).contains(&y);
                            }
                            let (from, to) = if rail.right { (bx, rail_x + 1.0) } else { (rail_x + rail_w - 1.0, bx + bw) };
                            (from..to).contains(&x) && (by - 48.0..by + bh + 48.0).contains(&y)
                        });
                    // While dragging, the window keeps the pointer: letting go
                    // outside the rail must come back here.
                    let over = in_rail || in_popover || cx.has_active_drag();
                    if !over && (rail.popover.is_some() || rail.pending.is_some()) {
                        rail.close_popover();
                        cx.notify();
                    }
                    if rail.click_through != Some(!over) {
                        rail.click_through = Some(!over);
                        pin::set_click_through(window, !over);
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    });
}
