//! Managr: a rail on an edge of the screen (right by default, left or
//! bottom): the apps pinned to every space, this space's apps, the spaces,
//! and rail items (Trash, Preferences). Hovering an icon opens a popover
//! with what's inside it; mods (mods.rs) can draw in place of an icon, in a
//! popover, or as a tile. Wide, the rail shows names beside its icons.

mod agents;
mod assets;
mod bus;
mod calendar;
mod capture;
mod core;
mod dock;
mod embed;
mod herdr_compat;
mod icons;
mod items;
mod last_space;
mod order;
mod palette;
use palette::p;
mod permissions;
mod prefs;
mod pin;
mod pinned;
mod spaces;
mod swipe;
mod surface;
mod tile;
mod state;
mod settings;
mod json_edit;
mod tabs;
mod menubar;
mod mods;
mod wm;
mod ui;
use ui::*;
mod placement;
use placement::*;
mod drag;
use drag::*;
mod pointer;
mod services;
mod popover;
use popover::{CardPlace, Pop};
use services::HERDR_OPEN;

use std::cell::Cell;
use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, FontWeight, Hsla, Pixels, SharedString, Window, WindowBounds, WindowKind, WindowOptions,
    div, px, rgb, size,
};
use rift_client::{ReactorCommand, RiftCommand, WorkspaceData};

/// How long the pointer rests on an icon before its popover opens. Once one
/// is open, moving to another icon switches at once.
const HOVER_DELAY: Duration = Duration::from_millis(150);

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
}

/// Space between a label (or its shortcut) and the rail's edge, clear of the
/// running triangles that sit on the screen-side edge.
const LABEL_MARGIN: f32 = 20.;

/// The wide rail's row of spaces: how many show at once (more slide), and
/// the distance from one tile to the next.
const SPACES_FIT: usize = 4;
fn space_pitch() -> f32 {
    tile() + 2.
}

/// The height of an app's row in the rail.
/// The running dot's distance from the rail's edge.
fn dot_inset() -> f32 {
    (tile() * 0.15).round()
}
/// From one app row to the next.
fn row_h() -> f32 {
    tile() + gap()
}

/// An entry in this space's group: an app, or one of Managr's tiles.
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
    let plugin = mods::by_tile_title(window_title).unwrap_or_else(|| window_title.trim_start_matches("Managr · ").to_lowercase());
    format!("tile:{plugin}")
}

struct Rail {
    /// Where a drag of the rail's inner edge started (or last switched).
    /// Where a drag of the rail's inner edge started, and the icon size then.
    resize_from: Option<(f32, f32)>,
    /// `icon_size` in the rail's settings (wide always uses the standard).
    icon_size: f32,
    /// The apps area as last laid out, and what the rail's length gives up
    /// so it ends on a whole icon.
    apps_box: Rc<Cell<Option<Bounds<Pixels>>>>,
    trim: f32,
    /// The rail is switched off (Managr stays in the menu bar).
    rail_hidden: bool,
    /// Whether the window is shown as `rail_hidden` says (set when drawing).
    shown_as: Option<bool>,
    /// The first space shown in the bottom row (wide rail), so the current
    /// one stays in view when there are more than fit.
    spaces_first: usize,
    /// The Preferences window, when open.
    prefs_window: Option<gpui::WindowHandle<prefs::Prefs>>,
    /// The rail is on the screen's right edge (the default), else the left.
    right: bool,
    /// The window needs moving to the rail's edge (at start, or after the
    /// setting changed).
    reposition: bool,
    /// The screen the rail was last placed for (pin::screen_frames); when it
    /// changes (a new resolution, the Dock), the rail is placed again.
    screen_seen: Option<[f64; 8]>,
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
    /// Auto-hide: on, how much of the rail shows (0 hidden, 1 shown), whether
    /// it's coming or going, and since when the pointer has been away.
    autohide: bool,
    reveal: f32,
    revealing: bool,
    away_since: Option<std::time::Instant>,
    /// Where the row under the pointer starts, along the rail: a click can
    /// open its popover at once, lined up with it.
    hovered_at: f32,
    /// Rail items' views (mods with no app, at the rail's end), by name.
    item_views: HashMap<String, Result<gpui::AnyView, String>>,
    /// The apps area's scroll, and how far it could scroll when last logged.
    apps_scroll: gpui::ScrollHandle,
    /// The pinned apps' and the spaces' sizes along the rail (None: fit
    /// their contents), and where a divider drag started (pointer, size).
    /// The bus's version last drawn, and the app last in front (focusing an
    /// app settles its finished signals).
    pub(crate) bus_seen: u64,
    pub(crate) front_app: Option<String>,
    pinned_size: Option<f32>,
    spaces_size: Option<f32>,
    section_from: Option<(f32, f32)>,
    /// The popover the widget was last drawn for.
    widget_popover: Option<Pop>,
    /// Apps kept in the rail, Dock-style.
    pinned_apps: Vec<pinned::App>,
    /// Unpinned apps shown on every space while they run.
    all_spaces: Vec<String>,
    workspaces: Vec<WorkspaceData>,
    spaces: Vec<spaces::Space>,
    icons: icons::Icons,
    agents: Vec<agents::Agent>,
    /// Browser tabs by bundle id, refreshed when the app's popover opens.
    tabs: HashMap<String, Vec<tabs::Tab>>,
    wm_status: Option<String>,
    expanded: bool,
    /// Kept open, with windows moved over to make room.
    pinned: bool,
    /// Whether the window currently lets clicks through (pointer off the rail).
    click_through: Option<bool>,
    /// The open popover; where its row starts and how long it is, along the
    /// rail (y on a side, x on the bottom); and its drawn bounds.
    popover: Option<Pop>,
    popover_y: f32,
    popover_row_h: f32,
    popover_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// A popover waiting out the hover delay.
    pending: Option<Pop>,
}

impl Rail {
    fn new(wm_started: Result<(), String>, spaces: Vec<spaces::Space>, pinned: bool, cx: &mut Context<Self>) -> Self {
        let wm_status = wm_started.err();
        Self::start_services(wm_status.is_none(), cx);
        Rail { bus_seen: bus::version(), front_app: pin::frontmost_bundle(), resize_from: None, icon_size: saved_icon_size(), apps_box: Rc::default(), trim: 0., rail_hidden: saved_hidden(), shown_as: None, spaces_first: 0, prefs_window: None, rail_views: HashMap::new(), rail_mod: HashMap::new(), item_views: HashMap::new(), hovered_at: 0., autohide: saved_autohide(), reveal: if saved_autohide() { 0. } else { 1. }, revealing: false, away_since: None, apps_scroll: gpui::ScrollHandle::new(), pinned_size: saved_size("pinned_size"), spaces_size: saved_size("spaces_size"), section_from: None, right: saved_side() != items::Side::Left, at_bottom: saved_side() == items::Side::Bottom, anchor: saved_anchor(), length: saved_length(), margin: saved_margin(), reposition: true, screen_seen: None, last_space: last_space::LastSpace::load(), dragging: None, drop_at: None, pinned_box: Rc::default(), space_box: Rc::default(), space_order: order::load(), space_shown: Vec::new(), swipe: swipe::Swipe::default(), mods: mods::Mods::new(cx), widget_views: HashMap::new(), widget_popover: None, pinned_apps: pinned::load(), all_spaces: pinned::load_all_spaces(), workspaces: Vec::new(), spaces, icons: icons::Icons::default(), agents: Vec::new(), tabs: HashMap::new(), wm_status, expanded: pinned, pinned, click_through: None, popover: None, popover_y: 0., popover_row_h: 36., popover_bounds: Rc::default(), pending: None }
    }

    /// Saves the spaces (Preferences › Spaces); Rift's config follows.
    /// The current space's index (0 before the window manager reports).
    fn active_space(&self) -> usize {
        self.workspaces.iter().find(|w| w.is_active).map(|w| w.index).unwrap_or(0)
    }

    fn save_spaces(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = spaces::save(&self.spaces) {
            eprintln!("managr: cannot save spaces: {e}");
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
    /// From one row (an app or a space) to the next.
    fn pitch(&self) -> f32 {
        tile() + gap()
    }

    /// Reads the rail's settings again (settings.json changed: edited in
    /// Preferences or by hand) and applies them.
    fn reload_settings(&mut self, cx: &mut Context<Self>) {
        // What moves the window or Rift's gap: compared after, so a change
        // to anything else (a length dragged, a mod's setting) doesn't.
        let placed = |r: &Self| (r.side(), r.margin, r.pinned, r.rail_hidden, r.autohide);
        let before = placed(self);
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
        self.autohide = saved_autohide();
        if !self.autohide {
            self.reveal = 1.;
            self.revealing = false;
            self.away_since = None;
        }
        // The windows mod's settings: spaces (and Rift's copy of them) and
        // the apps pinned to all spaces.
        let spaces = spaces::load();
        if spaces != self.spaces {
            if let Err(e) = spaces::sync_rift_config(&spaces) {
                eprintln!("managr: cannot update Rift's config: {e}");
            }
            self.spaces = spaces;
        }
        self.pinned_apps = pinned::load();
        self.all_spaces = pinned::load_all_spaces();
        // Edited by hand or in Preferences: resized like a drag, not saved again.
        let size = saved_icon_size();
        if size != self.icon_size {
            self.set_icon_size(size, false, cx);
        }
        if placed(self) != before {
            self.reposition = true;
            self.sync_gap();
        }
        // Mods read their settings as they draw.
        cx.refresh_windows();
        cx.notify();
    }

    /// Tells Rift how much room the rail takes.
    /// A new icon size: a set length keeps the same icons (it scales with
    /// them), the window manager's room for the rail follows, and the size
    /// is saved when it came from a drag (`save`).
    fn set_icon_size(&mut self, size: f32, save: bool, cx: &mut Context<Self>) {
        let size = snap_icon(size);
        if size == self.icon_size {
            return;
        }
        if let Some(length) = self.length {
            let scaled = (length * size / self.icon_size).round();
            self.run(&items::Do::SetLength(Some(scaled)), cx);
        }
        self.icon_size = size;
        if save {
            let value = if size == STANDARD_ICON { serde_json::Value::Null } else { serde_json::Value::from(size as f64) };
            settings::set("rail", "icon_size", value);
        }
        self.reposition = true;
        self.sync_gap();
        self.close_popover();
        cx.notify();
    }

    /// The icon size in use: the saved one, or the standard with labels.
    fn apply_size(&self) {
        set_tile(if self.pinned { STANDARD_ICON } else { self.icon_size });
    }

    fn sync_gap(&self) {
        self.apply_size();
        // Hidden or hiding by itself: windows get the whole screen.
        rail_gaps(self.side(), self.pinned, self.margin, self.rail_hidden || self.autohide);
    }

    /// The rail's rectangle in its window: x, y, width, height.
    fn rect(&self, win: gpui::Size<Pixels>) -> (f32, f32, f32, f32) {
        rail_rect(&self.placement(), win.width.as_f32(), win.height.as_f32(), self.reveal)
    }

    /// Where the rail is when it's shown.
    fn shown_rect(&self, win: gpui::Size<Pixels>) -> (f32, f32, f32, f32) {
        rail_rect(&self.placement(), win.width.as_f32(), win.height.as_f32(), 1.)
    }

    fn placement(&self) -> Placement {
        Placement { at_bottom: self.at_bottom, right: self.right, labels: self.labels(), margin: self.margin, position: self.anchor, length: self.length, trim: self.trim }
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
        let tile_w = rail() - (rail() - tile());
        let icon = div()
            .w(px(tile_w))
            .h(px(tile()))
            .rounded_xl()
            .flex()
            .items_center()
            .justify_center()
            .child(match self.rail_views.get(bundle.as_deref().unwrap_or_default()).and_then(|v| v.as_ref().ok()).cloned() {
                // A plugin in the icon's place.
                Some(view) => view.into_any_element(),
                None => match image {
                // The whole tile, like the Dock: the picture has its own margin.
                Some(image) => gpui::img(image).size(px(tile())).into_any_element(),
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
        // What wants you in this app: a count on the icon's corner, red when
        // any of it is urgent, else grey.
        let signals = bundle.as_deref().map(bus::for_app).unwrap_or_default();
        let urgent = signals.iter().any(|s| s.get("urgency").and_then(|u| u.as_str()) == Some("high"));
        let icon = icon.when(!signals.is_empty(), |el| {
            el.child(
                div()
                    .absolute()
                    // At the box's corner, its center on the picture's corner
                    // (the 28 pt picture sits centered in the 40 pt box).
                    .top_0()
                    .right_0()
                    .min_w(px(14.))
                    .h(px(14.))
                    .px(px(3.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    // Not urgent: a dark grey, so white text reads on it.
                    .bg(rgb(if urgent { ui::ALERT } else { ui::QUIET_BADGE }))
                    .text_color(rgb(0xffffff))
                    // The digits sit a touch high when centered: down half a point.
                    .pt(px(1.))
                    .text_size(px(9.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(signals.len().to_string()),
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
        } else if has_widget || !signals.is_empty() || (has_windows && (browser || window_count > 1)) {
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
        // On the bottom each slot is one icon wide; on a side, the rail.
        let col = if self.at_bottom { tile() } else { rail() };
        let row = ui::row_with(format!("app-{name}").into(), expanded, col, lit, false, icon, label)

            // Running: a dot at the row's outer edge, like the Dock's (under
            // the icon on the bottom), brighter for the app in front. Every
            // running app has one, as in the Dock.
            .when(running, |el| {
                let dot = div().absolute().size(px(4.)).rounded_full().bg(if focused { p().fg } else { p().dim });
                el.child(if self.at_bottom {
                    dot.bottom(px(-5.)).left(px((tile() - 4.) / 2.))
                } else if self.right && !expanded {
                    // The row is laid out wide (labels or not), so its right
                    // end is past the narrow rail: the dot sits at the rail's
                    // own edge.
                    dot.left(px(rail() - dot_inset() - 4.)).top(px((tile() - 4.) / 2.))
                } else {
                    // On the left, or with labels (their right edge is the
                    // label's): the row's left edge.
                    dot.left(px(dot_inset())).top(px((tile() - 4.) / 2.))
                })
            });
        let drag = bundle.clone().map(|bundle| DragApp { name: name.clone(), bundle, pinned, image: drag_image, icon: None });
        self.hoverable_with_menu(row, pop, menu, cx)
            .when_some(action, |el, action| el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&action, cx))))
            // Drag to reorder, to pin, or (pinned) out of the rail to remove.
            .when_some(drag, |el, drag| {
                el.on_drag(drag, |app, _, _, cx| cx.new(|_| DragGhost { app: app.clone() }))
            })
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

    /// The end of the rail: the spaces, then the rail items (Trash,
    /// Preferences).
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
        // The rail's items (Trash, Preferences...): after the spaces, and
        // never scrolled.
        let item_rows = self.rail_item_rows(expanded || self.at_bottom, cx);
        let has_items = !item_rows.is_empty();
        if self.at_bottom {
            // On the bottom rail: the spaces side by side, a line, the items.
            let (size, shift) = self.spaces_window(tile() + gap());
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
                        .child(div().flex().items_center().gap(px(gap())).ml(px(-shift)).children(spaces)),
                )
                .when(has_items, |el| el.child(div().flex_none().w(px(1.)).h(px(tile() - 12.)).mx(px(4.)).bg(line_color())))
                .child(div().flex().items_center().gap(px(gap())).children(item_rows))
                .into_any_element();
        }
        if expanded {
            // More spaces than fit: the row slides to keep the current one in
            // view. It never scrolls by hand: a two-finger swipe here switches
            // spaces, and one gesture shouldn't do both. The items get a row
            // of their own below, after a thin line.
            let active = self.workspaces.iter().position(|w| w.is_active).unwrap_or(0);
            self.spaces_first = swipe::visible_from(self.spaces_first, active, SPACES_FIT);
            let shift = self.spaces_first as f32 * space_pitch();
            let row = div()
                .flex()
                .items_center()
                .gap_1()
                .px(px((rail() - tile()) / 2.))
                .w(px(EXPANDED))
                .child(
                    div()
                        .id("spaces")
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .on_scroll(swipe)
                        .child(div().flex().gap_0p5().ml(px(-shift)).children(spaces)),
                );
            return div()
                .flex()
                .flex_col()
                .child(row)
                .when(has_items, |el| {
                    el.child(group_line_in(EXPANDED))
                        .child(div().flex().items_center().gap(px(gap())).px(px((rail() - tile()) / 2.)).children(item_rows))
                })
                .into_any_element();
        }
        let (size, shift) = self.spaces_window(tile() + gap());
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
                    .child(div().flex().flex_col().gap(px(gap())).mt(px(-shift)).children(spaces)),
            )
            .when(has_items, |el| el.child(group_line_in(rail_width(expanded))))
            .child(div().flex().flex_col().gap(px(gap())).children(item_rows))
            .into_any_element()
    }

    /// The rail's items (`items` in the rail's settings): mods with no app,
    /// like Trash and Preferences. Each draws itself and handles its own
    /// clicks; hovering opens its card (or just its title). `square`: as a
    /// tile in a row (wide rail, bottom edge), else as a row.
    fn rail_item_rows(&mut self, square: bool, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let names = rail_items();
        names
            .into_iter()
            .map(|name| {
                let view = match self.item_views.get(&name) {
                    Some(Ok(view)) => view.clone().into_any_element(),
                    // Not loaded (or broken): its icon, so the rail stays whole.
                    _ => {
                        let icon = mods::icon(&name).filter(|i| assets::has_icon(i)).unwrap_or_else(|| "blocks".into());
                        div().size_7().flex().items_center().justify_center().child(assets::icon(&icon).size_4().text_color(p().muted)).into_any_element()
                    }
                };
                let pop = Some(Pop::Item { name: name.clone() });
                let lit = self.popover == pop;
                let id = SharedString::from(format!("item-{name}"));
                let row = if square {
                    div()
                        .id(id)
                        .group("rail-row")
                        .relative()
                        .size(px(tile()))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(backdrop(lit))
                        .child(view)
                } else {
                    let title = mods::title(&name).unwrap_or_else(|| name.clone());
                    row_in(id, false, rail(), lit, view, div().child(title))
                };
                // A click opens its card at once (no hover delay). Items that
                // act on a click themselves (Trash opens the Trash) stop it
                // reaching here.
                let open = pop.clone();
                self.hoverable(row, pop, cx)
                    .on_click(cx.listener(move |rail, _, _, cx| {
                        rail.pending = None;
                        rail.open(open.clone(), cx);
                        rail.popover_y = rail.hovered_at;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// Loads the rail items' views (sized like an app's tile), once each.
    fn load_rail_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names = rail_items();
        self.item_views.retain(|k, _| names.contains(k));
        let tile_w = rail() - (rail() - tile());
        for name in names {
            if self.item_views.contains_key(&name) {
                continue;
            }
            let props = serde_json::json!({"place": "rail", "size": "icon", "width": tile_w, "height": tile(), "icon": ui::icon_props()});
            let loaded = self.mods.load(&name, &format!("item:{name}"), props, window, cx);
            if let Err(e) = &loaded {
                eprintln!("managr: rail item {name}: {e}");
            }
            self.item_views.insert(name, loaded);
        }
    }

    /// A tile in the rail: named and iconed by its plugin, in its space.
    /// Click brings it forward; right-click offers Close. No popover: the
    /// tile is already on screen (collapsed, hovering names it).
    fn tile_row(&mut self, win: rift_client::WindowData, expanded: bool, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let plugin = mods::by_tile_title(&win.title);
        let title = win.title.strip_prefix("Managr · ").unwrap_or(&win.title).to_string();
        let icon_name = plugin.as_deref().and_then(mods::icon).filter(|i| assets::has_icon(i)).unwrap_or_else(|| "app-window".into());
        let focused = win.is_focused;
        // On the bottom each slot is one icon wide; on a side, the rail.
        let col = if self.at_bottom { tile() } else { rail() };
        let tile_w = tile();
        let icon = div()
            .relative()
            .w(px(tile_w))
            .h(px(tile()))
            .flex()
            .items_center()
            .justify_center()
            .when(focused, |el| el.child(backdrop_filled()))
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
            Do::Signal { source, id } => bus::act(source, id),
            Do::DismissSignal { source, id } => {
                bus::send(&serde_json::json!({ "op": "dismiss", "source": source, "id": id }));
                cx.notify();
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
            // A terminal in Herdr: focused there, and Herdr brought forward.
            Do::FocusPane(terminal) => {
                let _ = Command::new("herdr-app").args(["do", "pane.focus", "--terminal", terminal]).spawn();
                let _ = Command::new("open").args(["-a", "Herdr"]).spawn();
            }
            Do::OpenApp(bundle) => {
                // `open` sends the reopen event, so an app with no windows opens one.
                let _ = Command::new("open").args(["-b", bundle]).spawn();
            }
            // Pinned on all spaces if it's shown on all of them, else to this
            // space (where its windows then open too).
            Do::Pin { name, bundle } => {
                if self.all_spaces.contains(bundle) {
                    self.all_spaces.retain(|b| b != bundle);
                    pinned::save_all_spaces(&self.all_spaces);
                    self.pinned_apps = pinned::with(&self.pinned_apps, pinned::App { name: name.clone(), bundle: bundle.clone() });
                    pinned::save(&self.pinned_apps);
                } else {
                    let space = self.active_space();
                    self.run(&items::Do::AssignApp { space, bundle: bundle.clone() }, cx);
                }
                self.close_popover();
                cx.notify();
            }
            // Pinned on all spaces: still shown on them while it runs.
            // Pinned to a space: no longer kept (or sent) there.
            Do::Unpin(bundle) => {
                if self.pinned_apps.iter().any(|a| &a.bundle == bundle) {
                    self.pinned_apps = pinned::without(&self.pinned_apps, bundle);
                    pinned::save(&self.pinned_apps);
                    if !self.all_spaces.contains(bundle) {
                        self.all_spaces.push(bundle.clone());
                        pinned::save_all_spaces(&self.all_spaces);
                    }
                } else if let Some(space) = self.spaces.iter().position(|s| s.apps.contains(bundle)) {
                    self.run(&items::Do::UnassignApp { space, bundle: bundle.clone() }, cx);
                }
                self.close_popover();
                cx.notify();
            }
            Do::AllSpaces { name, bundle, on } => {
                let pinned_here = self.spaces.iter().position(|s| s.apps.contains(bundle));
                let pinned_all = self.pinned_apps.iter().any(|a| &a.bundle == bundle);
                match (*on, pinned_all, pinned_here) {
                    // Pinned to a space: pinned on all of them instead.
                    (true, _, Some(space)) => {
                        self.run(&items::Do::UnassignApp { space, bundle: bundle.clone() }, cx);
                        self.pinned_apps = pinned::with(&self.pinned_apps, pinned::App { name: name.clone(), bundle: bundle.clone() });
                        pinned::save(&self.pinned_apps);
                    }
                    (true, false, None) => {
                        if !self.all_spaces.contains(bundle) {
                            self.all_spaces.push(bundle.clone());
                            pinned::save_all_spaces(&self.all_spaces);
                        }
                    }
                    // Pinned on all spaces: pinned to this one instead.
                    (false, true, _) => {
                        self.pinned_apps = pinned::without(&self.pinned_apps, bundle);
                        pinned::save(&self.pinned_apps);
                        let space = self.active_space();
                        self.run(&items::Do::AssignApp { space, bundle: bundle.clone() }, cx);
                    }
                    (false, false, _) => {
                        self.all_spaces.retain(|b| b != bundle);
                        pinned::save_all_spaces(&self.all_spaces);
                    }
                    (true, true, None) => {}
                }
                self.close_popover();
                cx.notify();
            }
            Do::Forget(bundle) => {
                self.pinned_apps = pinned::without(&self.pinned_apps, bundle);
                pinned::save(&self.pinned_apps);
                if self.all_spaces.contains(bundle) {
                    self.all_spaces.retain(|b| b != bundle);
                    pinned::save_all_spaces(&self.all_spaces);
                }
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
            Do::SetLength(length) => {
                self.length = *length;
                settings::set("rail", "length", length.map_or(serde_json::Value::Null, |l| serde_json::Value::from(l.round() as f64)));
                cx.notify();
            }
            Do::SetIconSize(size) => {
                self.set_icon_size(*size, true, cx);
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
            Do::SetRailWidth(width) => {
                // Wide is the rail with names beside its icons.
                let labels = *width == items::RailWidth::Wide;
                if labels != self.pinned {
                    self.toggle_pinned(cx);
                }
                self.sync_gap();
                self.close_popover();
                cx.notify();
            }
        }
    }

}

impl Render for Rail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.apply_size();
        // The apps area holds whole icons: the rail gives up the part of one
        // that would show, the same on every space (measured last frame, so
        // it settles next).
        if let Some(b) = self.apps_box.get() {
            let room = if self.at_bottom { b.size.width } else { b.size.height }.as_f32() + self.trim;
            let trim = whole_icons_trim(room, tile() + gap(), gap());
            if (trim - self.trim).abs() > 0.5 {
                self.trim = trim;
                cx.notify();
            }
        }
        // The rail's and popovers' looks are theirs: their mods' surfaces.
        let rail_surface = mods::surface("rail").unwrap_or_default();
        let pop_surface = mods::surface("popover").unwrap_or(mods::Surface { radius: 14., ..Default::default() });
        let rail_glass = rail_surface.glass;
        let pop_glass = pop_surface.glass;
        // Text fits the clearest glass it's drawn on.
        let clearest = [(rail_glass, rail_surface.tint), (pop_glass, pop_surface.tint)]
            .into_iter()
            .filter(|(g, _)| *g)
            .map(|(_, t)| t)
            .reduce(f32::min);
        palette::set_glass_tint(clearest);
        // Move the window to the rail's edge (at start, or after the setting
        // changed).
        // Moving to or from the bottom resizes the window; done during
        // GPUI's update, GPUI misses the new size and lays the rail out for
        // the old one (off the new window).
        // GPUI can miss a resize (see pin::resend_view_size_in): when its size
        // and the window's disagree, it hears it again after this frame.
        if let Some((w, h)) = pin::view_size(window) {
            let v = window.viewport_size();
            if (v.width.as_f32() as f64 - w).abs() > 0.5 || (v.height.as_f32() as f64 - h).abs() > 0.5 {
                eprintln!("managr: GPUI missed a resize ({}x{}, the window is {w}x{h}); sending it again", v.width.as_f32(), v.height.as_f32());
                if let Some(native) = pin::native(window) {
                    // A task runs on the next turn of the run loop, with GPUI
                    // idle, so it can take the size this time.
                    cx.spawn(async move |_, _| pin::resend_view_size_in(native)).detach();
                }
            }
        }
        if self.reposition {
            self.reposition = false;
            let (right, bottom) = (self.right, self.at_bottom);
            if let Some(native) = pin::native(window) {
                // Outside GPUI's update (a task, on the next turn of the run
                // loop), so GPUI hears the new size.
                cx.spawn(async move |_, _| pin::place_rail_in(native, right, bottom, SIDE_WINDOW as f64, BOTTOM_WINDOW as f64)).detach();
            }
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
            tiles: mods::launchable().into_iter().filter(|(n, _)| mods::is_enabled(n)).collect(),
        });
        let (widget, widget_surface) = self.popover_widget(window, cx);
        let expanded = self.labels();
        // Owned, so drawing rows (which caches icons) can borrow self.
        let active_space = self.workspaces.iter().find(|w| w.is_active).cloned();
        let active = active_space.as_ref();

        // Workspaces: Lucide icons (any text works too), the active one lit.
        let workspaces = self.workspaces.clone();
        let workspaces = workspaces.iter().map(|w| {
            let index = w.index;
            let tile_w = rail() - (rail() - tile());
            let icon = div()
                .relative()
                .w(px(tile_w))
                .h(px(tile()))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if w.is_active { p().fg } else { p().muted })
                .when(w.is_active, |el| el.child(backdrop_filled()))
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
                    .relative()
                    .size(px(tile()))
                    .flex_none()
                    .child(backdrop(lit))
                    .child(icon);
                return self.hoverable(tile, pop, cx).on_click(switch);
            }
            // On the bottom each slot is one icon wide; on a side, the rail.
        let col = if self.at_bottom { tile() } else { rail() };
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
            AppEntry { name, bundle, here, elsewhere, running, pinned }
        };
        // A pinned app being dragged leaves its place, as in the Dock.
        let lifted = self.dragging.as_ref().filter(|d| d.pinned).map(|d| d.bundle.clone());
        let pinned_entries: Vec<AppEntry> = self
            .pinned_apps
            .iter()
            .filter(|a| Some(&a.bundle) != lifted.as_ref())
            .enumerate()
            .map(|(_, a)| entry(a.name.clone(), Some(a.bundle.clone()), true))
            // Then the unpinned apps on all spaces, while they run.
            .chain(
                self.all_spaces
                    .iter()
                    .filter(|b| is_running(b) && !self.pinned_apps.iter().any(|a| &a.bundle == *b))
                    .map(|b| entry(pinned::app(b).name, Some(b.clone()), false)),
            )
            .collect();
        // Shown up top (pinned or on all spaces), so not again below.
        let is_pinned = |name: &str, bundle: Option<&str>| {
            self.pinned_apps.iter().any(|a| Some(a.bundle.as_str()) == bundle || a.name == name)
                || bundle.is_some_and(|b| self.all_spaces.iter().any(|x| x == b))
        };
        let mut space_entries: Vec<AppEntry> = Vec::new();
        // Pinned to this space: here whether or not they're running.
        let active_index = active.map(|w| w.index).unwrap_or(0);
        for bundle in self.spaces.get(active_index).map(|s| s.apps.clone()).unwrap_or_default() {
            if !is_pinned("", Some(&bundle)) {
                space_entries.push(entry(pinned::app(&bundle).name, Some(bundle), false));
            }
        }
        // Managr's own windows here are tiles: listed as themselves below.
        let tiles: Vec<rift_client::WindowData> = active
            .map(|w| w.windows.iter().filter(|x| x.bundle_id.as_deref() == Some(pin::MANAGR)).cloned().collect())
            .unwrap_or_default();
        for win in active.map(|w| w.windows.as_slice()).unwrap_or_default() {
            if win.bundle_id.as_deref() == Some(pin::MANAGR) {
                continue;
            }
            let name = win.app_name.clone().unwrap_or_else(|| "?".into());
            let helper = win.bundle_id.as_deref().is_some_and(pin::is_system_helper);
            if !helper && !is_pinned(&name, win.bundle_id.as_deref()) && !space_entries.iter().any(|e| e.name == name || (e.bundle.is_some() && e.bundle == win.bundle_id)) {
                space_entries.push(entry(name, win.bundle_id.clone(), false));
            }
        }
        // Running with no windows: shown only in the space it was last used in.
        for (name, bundle) in items::windowless(&running, &self.workspaces) {
            if !is_pinned(&name, Some(&bundle))
                && !pin::is_system_helper(&bundle)
                && self.last_space.here(&bundle, active_index)
                && !space_entries.iter().any(|e| e.bundle.as_deref() == Some(bundle.as_str()))
            {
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
        let (size, col) = ("icon", rail());
        let tile_w = col - (rail() - tile());
        let space_apps = space_items.iter().filter_map(|i| match i {
            SpaceItem::App(e) => Some(e),
            SpaceItem::Tile(_) => None,
        });
        for e in pinned_entries.iter().chain(space_apps) {
            let Some(bundle) = e.bundle.clone() else { continue };
            let Some(plugin) = mods::for_app(&bundle, mods::Place::Rail) else {
                self.rail_views.remove(&bundle);
                continue;
            };
            let props = serde_json::json!({"place": "rail", "size": size, "width": tile_w, "height": tile(), "icon": ui::icon_props(), "app": bundle, "name": e.name});
            // Keyed by the mod too: when the rail's routes give the app
            // another mod, that one loads.
            let key = format!("rail:{bundle}:{plugin}");
            if !self.mods.set_props(&key, props.clone(), cx) || !self.rail_views.contains_key(&bundle) || self.rail_mod.get(&bundle) != Some(&plugin) {
                self.rail_mod.insert(bundle.clone(), plugin.clone());
                let loaded = self.mods.load(&plugin, &key, props, window, cx);
                if let Err(err) = &loaded {
                    eprintln!("managr: plugin {plugin} for {bundle}: {err}");
                }
                self.rail_views.insert(bundle, loaded);
            }
        }
        self.load_rail_items(window, cx);
        let pinned_rows: Vec<_> = pinned_entries.into_iter().map(|e| self.app_row(e, expanded, cx)).collect();
        let has_pinned = !pinned_rows.is_empty();
        let space_rows: Vec<_> = space_items
            .into_iter()
            .map(|item| match item {
                SpaceItem::App(e) => self.app_row(e, expanded, cx),
                SpaceItem::Tile(w) => self.tile_row(w, expanded, cx),
            })
            .collect();

        // The popover beside the rail, anchored to the hovered row.
        // The rail sits on its edge; popovers open beside it, toward the
        // screen's middle (above it, on the bottom).
        let win = window.viewport_size();
        let (win_w, win_h) = (win.width.as_f32(), win.height.as_f32());
        let (rail_x, rail_y, rail_w, rail_h) = self.rect(win);
        let at_bottom = self.at_bottom;
        let right = self.right;
        let anchor_mid = self.popover_y + self.popover_row_h / 2.;
        let last_w = self.popover_bounds.get().map(|b| b.size.width.as_f32());
        let card_top: Cell<Option<f32>> = Cell::new(None);
        let place = CardPlace { win_w, win_h, rail_x, rail_y, rail_w, at_bottom, right, anchor_mid, last_w, pop_glass, pop_surface, expanded };
        let popover = self.popover.clone().and_then(|pop| self.popover_card(pop, &place, widget, widget_surface, &card_top, cx));
        let status = self.wm_status.clone();
        // Liquid Glass behind the popover, placed where the card is drawn this
        // frame. Its height is from the last frame, so if the card was
        // elsewhere or another size then, draw once more to settle.
        let popover_glass = match (card_top.get(), self.popover_bounds.get()) {
            (Some(top), Some(b)) => {
                if (b.origin.y.as_f32() - top).abs() > 0.5 {
                    window.request_animation_frame();
                }
                // Where and how wide it was drawn: a title-only card is as
                // wide as its title.
                Some([
                    b.origin.x.as_f32() as f64,
                    top as f64,
                    b.size.width.as_f32() as f64,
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
        // The rail is Liquid Glass with its surface's tint over it, or solid.
        let rail_radius = rail_surface.radius;
        let rail_bg = if rail_glass {
            pin::set_rail_glass(window, Some([rail_x as f64, rail_y as f64, rail_w as f64, rail_h as f64, rail_radius as f64]));
            // Rounded itself: GPUI clips children to the rail's rectangle,
            // not to its rounded corners.
            vec![div().absolute().top_0().left_0().size_full().rounded(px(rail_radius)).bg(glass_tint(p().rail, rail_surface)).into_any_element()]
        } else {
            pin::set_rail_glass(window, None);
            vec![div().absolute().top_0().left_0().size_full().rounded(px(rail_radius)).bg(p().rail).into_any_element()]
        };
        // What the rail holds, in order: pinned apps, this space's apps, the
        // spaces, the rail items. Top down on a side, left to right on the
        // bottom. Pinned apps, the space's apps and the spaces each scroll on
        // their own; the lines between them drag to resize.
        let body: gpui::AnyElement = if at_bottom {
            let line = || div().flex_none().w(px(1.)).h(px(tile() - 12.)).mx(px(4.)).bg(line_color());
            let show_pinned = !pinned_rows.is_empty() || self.dragging.is_some();
            let show_space = !space_rows.is_empty() || self.dragging.is_some();
            let pinned_rows: Vec<gpui::AnyElement> = pinned_rows.into_iter().map(|r| r.into_any_element()).collect();
            let space_rows: Vec<gpui::AnyElement> = space_rows.into_iter().map(|r| r.into_any_element()).collect();
            let pinned_group = show_pinned.then(|| self.drop_group(Group::Pinned, pinned_rows, cx));
            let space_group = show_space.then(|| self.drop_group(Group::Space, space_rows, cx));
            let strip = self.bottom(workspaces, false, cx);
            let pinned_size = self.pinned_size;
            let pinned_divider = has_pinned.then(|| self.divider(true, line().into_any_element()));
            let spaces_divider = self.divider(false, line().into_any_element());
            div()
                .size_full()
                .flex()
                .items_center()
                .px(px((rail() - tile()) / 2.))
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
                        .child(measure(self.apps_box.clone()))
                        .children(space_group),
                )
                .child(spaces_divider)
                .child(strip)
                .into_any_element()
        } else {
            let line_w = rail_width(expanded);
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
            // A line after the pinned apps, on every space (the apps below
            // belong to this one, if it has any).
            let pinned_divider = has_pinned.then(|| self.divider(true, group_line_in(line_w).into_any_element()));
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
                    .child(measure(self.apps_box.clone()))
                    .children(space_group),
            )
            // At the end: the spaces, then the rail items. Wide, the spaces
            // sit side by side (swipe left or right); narrow, stacked (swipe
            // up or down).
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
            .on_drag_move::<ResizeSection>(cx.listener(Self::on_section_drag))
            .on_drag_move::<ResizeLength>(cx.listener(Self::on_length_drag))
            .on_drag_move::<ResizeRail>(cx.listener(Self::on_width_drag))
            .on_drag_move::<DragApp>(cx.listener(Self::on_app_drag))
            .on_mouse_up_out(gpui::MouseButton::Left, cx.listener(Self::on_release_outside))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(Self::on_release))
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
            // On the bottom, the top edge: taller makes the icons bigger.
            .when(at_bottom, |el| el.child(
                div()
                    .id("rail-resize")
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(6.))
                    .cursor(gpui::CursorStyle::ResizeUpDown)
                    .on_drag(ResizeRail, |_, _, _, cx| cx.new(|_| ResizeRail)),
            ))
            )
    }
}

/// Managr was called marmot, then Sidestep: move their folders over once,
/// and point Rift's rules for Managr's own windows at the new bundle id.
fn move_old_config() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let moves = [
        (home.join(".config/sidestep"), home.join(".config/managr")),
        (home.join(".config/marmot"), home.join(".config/managr")),
        (home.join("Library/Application Support/Sidestep"), mods::support()),
    ];
    for (old, new) in moves {
        if old.is_dir() && !new.exists() {
            if let Err(e) = std::fs::rename(&old, &new) {
                eprintln!("managr: cannot move {} to {}: {e}", old.display(), new.display());
            }
        }
    }
    let rift = spaces::rift_config();
    if let Ok(text) = std::fs::read_to_string(&rift) {
        let new = spaces::renamed_rules(&text);
        if new != text {
            let _ = settings::write_atomic(&rift, &new);
        }
    }
    // Mod storage moved to Application Support when widgets became mods.
    let (old, new) = (home.join(".config/managr/widgets"), mods::support().join("storage"));
    if old.is_dir() && !new.exists() {
        let _ = std::fs::create_dir_all(mods::support());
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("managr: cannot move {} to {}: {e}", old.display(), new.display());
        }
    }
}

fn main() {
    // Rift's crash-recovery helper re-runs this executable.
    rift_wm::embed::handle_recovery_arg();
    // `Managr --tile <plugin>`: the plugin alone in an ordinary window,
    // for Rift to tile among app windows (no rail, no second Rift).
    if let [_, flag, plugin, ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && flag == "--tile"
    {
        tile::run(plugin.clone());
        return;
    }
    // `managr signal …`: sends to the running Managr's bus, then exits.
    if let [_, verb, rest @ ..] = std::env::args().collect::<Vec<_>>().as_slice()
        && verb == "signal"
    {
        std::process::exit(bus::command(rest));
    }
    move_old_config();
    // The rail's settings moved from state.json to settings.json (spec 0.2).
    settings::migrate();
    // So did routes (into the rail's and popovers' settings) and switched-off mods.
    mods::migrate();
    // `managr --tabs <bundle id>`: print a browser's tabs and how long reading took.
    let args: Vec<String> = std::env::args().collect();
    // `managr --agents`: print the first agent lists herdr-core gives.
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
    // The signal bus: anything can tell the rail what wants you.
    bus::serve();
    dock::probe();
    gpui_platform::application().with_assets(assets::Assets).run(|cx: &mut App| {
        let spaces = spaces::load();
        if let Err(e) = spaces::sync_rift_config(&spaces) {
            eprintln!("managr: cannot update Rift's config: {e}");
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
        rail_gaps(saved_side(), pinned, saved_margin(), hidden || saved_autohide());
        let wm_started = wm::start();
        if let Err(e) = &wm_started {
            eprintln!("managr: window engine not started: {e}");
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
                    cx.observe_window_appearance(window, |rail: &mut Rail, window, cx| {
                        follow_appearance(window);
                        mods::apply_theme(cx);
                        // Mods draw from theme() only when they render again.
                        rail.mods.refresh_all(cx);
                        cx.refresh_windows();
                        cx.notify();
                    })
                    .detach();
                    Rail::new(wm_started, spaces, pinned, cx)
                })
            })
            .expect("cannot open the managr rail");
        let _ = handle.update(cx, |_, window, _| pin::always_on_top(window));
        // The window is placed on its edge as it first draws (pin::place_rail_in:
        // up to the menu bar on a side, along the bottom on the bottom).
        // Hover, click-through, auto-hide and chores, about 30 times a second.
        pointer::track(handle, cx);
        // Mods in windows of their own (for now, named in MANAGR_SURFACES).
        surface::open_from_env(cx);
    });
}
