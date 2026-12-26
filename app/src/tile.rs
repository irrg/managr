//! A plugin as a tile among windows: `Managr --tile <plugin>` opens one
//! ordinary window, titled "Managr · <title>", that hosts the plugin.
//!
//! It runs as its own process, a helper app of its own (so ⌘-Tab shows its
//! name), and to a window manager it's another app's window, titled
//! "Managr · <title>", which the rail recognizes as a tile.
//!
//! A tile hosts one plugin, or a stack of them (`"stack"` in a plugin's
//! `mod.json`), each loaded on its own and placed top to bottom. A stack
//! with a `titlebar` mod draws its own title strip; otherwise the tile
//! draws one. The window first fits its content, then the window manager
//! (or you) sizes it and the plugins fill what they're given.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, App, AppContext, Bounds, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Window, WindowBounds, WindowOptions, div, px, size,
};

use crate::{assets, helper_app, herdr_compat, mods, palette};

/// One plugin in the tile.
struct Child {
    /// `music`, or `herdr:asks` for one of herdr-app's mods.
    name: String,
    /// Its key among this process's loaded plugins.
    key: String,
    view: Option<Result<AnyView, String>>,
}

struct Tile {
    title: String,
    /// The tile's mod's icon (a Lucide name), for the title bar.
    icon: Option<String>,
    children: Vec<Child>,
    /// The stack brings its own title strip.
    own_chrome: bool,
    /// The mods in it are Managr's choice (one mod, with the title bar),
    /// or a built-in stack's: a stack of yours draws its built-ins capped
    /// (MAN-37).
    hosted_by_managr: bool,
    mods: mods::Mods,
    /// The plugins' natural size, measured while the tile settles.
    content: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Settled: from now on the window manager (or you) decides its size.
    sized: bool,
    /// When the plugins were loaded: they may draw placeholders first (Music,
    /// before Music.app answers), so the size follows them for a moment.
    loaded_at: Option<Instant>,
}

/// How long a new tile keeps fitting its plugins before handing its size to
/// the window manager.
const SETTLE: Duration = Duration::from_millis(1500);
/// The width a tile's plugins are first asked for, and the widest a new
/// tile fits them at; and the window's limits.
const PREFERRED_W: f32 = 468.;
const MIN: (f32, f32) = (220., 100.);
/// What a tile with a set size leaves between it and the screen's edges.
const SCREEN_MARGIN: f64 = 24.;
/// The tile's own title strip, for stacks without a titlebar mod.
const HEADER: f32 = 28.;

impl Tile {
    fn props(&self, child: &Child, width: f32, height: f32) -> serde_json::Value {
        let size = if child.name == "titlebar" { "titlebar" } else { "card" };
        serde_json::json!({ "place": "tile", "size": size, "width": width, "height": height, "title": self.title, "icon": self.icon })
    }

    fn header(&self) -> impl IntoElement {
        let p = palette::p();
        div()
            .id("tile-header")
            .h(px(HEADER))
            .flex_none()
            .flex()
            .items_center()
            .pl_3()
            .pr_1()
            .gap_2()
            .border_b_1()
            .border_color(p.border)
            .child(
                // Everything but the close button moves the window.
                div()
                    .id("tile-drag")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .on_mouse_down(gpui::MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id("tile-close")
                    .size_6()
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(p.hover))
                    .on_click(|_, window, _| window.remove_window())
                    .child(assets::icon("x").size_3p5().text_color(p.muted)),
            )
    }
}

impl Render for Tile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view_size = window.viewport_size();
        // Load each plugin the first time.
        if self.loaded_at.is_none() {
            for i in 0..self.children.len() {
                let props = self.props(&self.children[i], PREFERRED_W, 0.);
                let (name, key) = (self.children[i].name.clone(), self.children[i].key.clone());
                let view = match name.strip_prefix("herdr:") {
                    Some(m) => self.mods.load_herdr_mod(m, window, cx),
                    None => self.mods.load_under(&name, &key, props, self.hosted_by_managr, window, cx),
                };
                if let Err(e) = &view {
                    eprintln!("managr: tile plugin {name}: {e}");
                }
                self.children[i].view = Some(view);
            }
            self.loaded_at = Some(Instant::now());
        }
        let header_h = if self.own_chrome { 0. } else { HEADER };
        if !self.sized {
            // While it settles, the window takes the plugins' natural size.
            if let Some(b) = self.content.get() {
                let want = size(b.size.width.max(px(MIN.0)), (b.size.height + px(header_h)).max(px(MIN.1)));
                let have = window.viewport_size();
                if (want.width - have.width).abs() > px(1.) || (want.height - have.height).abs() > px(1.) {
                    window.resize(want);
                }
            }
            if self.loaded_at.is_some_and(|t| t.elapsed() >= SETTLE) {
                self.sized = true;
                // The width the plugins drew at is the narrowest they read
                // well at: the window keeps it as its minimum.
                if let Some(b) = self.content.get() {
                    crate::pin::set_min_size(window, b.size.width.max(px(MIN.0)).as_f32() as f64, MIN.1 as f64);
                }
                // The last plugin takes the room the others leave.
                if let Some(last) = self.children.last() {
                    self.mods.fill(&last.key, cx);
                }
            } else {
                cx.spawn(async |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        } else {
            // Since then: tell the plugins the width they have now.
            let w = view_size.width.as_f32();
            let h = (view_size.height - px(header_h)).as_f32().max(0.);
            // The title bar mod takes its bar's height (the theme's
            // tile.barHeight); the mods under it get the rest, so one that
            // fills its height isn't cut off at the window's bottom.
            let bar = if self.children.first().is_some_and(|c| c.name == "titlebar") {
                crate::theme::current().scoped("titlebar").component.pointer("/tile/barHeight").and_then(|v| v.as_f64()).unwrap_or(0.) as f32
            } else {
                0.
            };
            for i in 0..self.children.len() {
                let mine = if self.children[i].name == "titlebar" { bar } else { (h - bar).max(0.) };
                let props = self.props(&self.children[i], w, mine);
                let key = self.children[i].key.clone();
                self.mods.set_props(&key, props, cx);
            }
        }
        let p = palette::p();
        let last = self.children.len().saturating_sub(1);
        let column = div().flex().flex_col().children(self.children.iter().enumerate().map(|(i, c)| {
            let view = match c.view.clone() {
                Some(Ok(view)) => view.into_any_element(),
                Some(Err(e)) => div().p_4().text_sm().text_color(p.dim).child(e).into_any_element(),
                None => div().into_any_element(),
            };
            // Settled: the last plugin fills the rest of the window.
            div().flex_none().when(self.sized && i == last, |el| el.flex_1().min_h_0()).child(view)
        }));
        let measured = self.content.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface)
            .text_color(p.fg)
            .when(!self.own_chrome, |el| el.child(self.header()))
            .child(if self.sized {
                column.flex_1().min_h_0().into_any_element()
            } else {
                // Measured at the plugins' own width: placed absolutely, it
                // shrinks to what they draw, at most the window's starting
                // width (PREFERRED_W), and isn't held to the window's size.
                div()
                    .relative()
                    .flex_1()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .flex()
                            .flex_col()
                            .max_w(px(PREFERRED_W))
                            .child(
                                gpui::canvas(
                                    move |b, window, _| {
                                        if measured.get() != Some(b) {
                                            measured.set(Some(b));
                                            window.refresh();
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full(),
                            )
                            .child(column),
                    )
                    .into_any_element()
            })
    }
}

/// Opens `plugin` as a tile: a new Managr process in tile mode. A
/// launchable mod (`"launch": true`, switched on) opens through its app in
/// ~/Applications/Managr, or comes forward if it's open already.
pub fn open(plugin: &str) {
    if let Some(other) = mods::id_clash(plugin) {
        eprintln!("managr: {}", mods::id_clash_message(plugin, &other));
        return;
    }
    let Some(app) = crate::pin::app_bundle() else {
        eprintln!("managr: cannot find Managr.app to open a tile");
        return;
    };
    if let Some(own) = crate::launchable::app_for(plugin) {
        // Like opening it from Finder: one copy, and its mod from its
        // Info.plist (launched()).
        if !crate::pin::activate_bundle(&bundle_id(plugin)) {
            let _ = helper_app::open(&[], &own, &[]).spawn();
        }
        return;
    }
    // Through a helper app of its own, so ⌘-Tab and the Dock (which read
    // only a bundle's name) call it by the mod's title. Else as Managr.
    let launch = helper(plugin, &app).unwrap_or(app);
    let _ = helper_app::open(&["-n"], &launch, &["--tile", plugin]).spawn();
}

/// A tile's helper app (`Tiles/<mod>.app` in Application Support): its
/// own name (the mod's title), bundle id and icon, and as its program a
/// signed copy of Managr's. Made or brought up to date each time the tile
/// opens. Launchable mods' apps are in ~/Applications/Managr instead
/// (launchable.rs).
fn helper(plugin: &str, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    if plugin.is_empty() || plugin.contains('/') || plugin.starts_with('.') {
        return None;
    }
    let title = mods::title(plugin).unwrap_or_else(|| plugin.to_string());
    let id = tile_id(plugin);
    let (bundle, icon) = (bundle_id(plugin), icon_of(plugin));
    helper_app::helper_app_in("Tiles", &id, &spec(plugin, &title, &bundle, icon.as_deref()), managr)
}

/// What a tile's app is: named `title`, an agent app (made regular as the
/// tile opens), showing `plugin`, with `icon` (icon_of) drawn as its own.
pub fn spec<'a>(plugin: &'a str, title: &'a str, bundle_id: &'a str, icon: Option<&'a str>) -> helper_app::Spec<'a> {
    helper_app::Spec { title, bundle_id, background: false, mod_name: Some(plugin), icon }
}

/// A mod's icon for its app, when it's one Managr ships.
pub fn icon_of(plugin: &str) -> Option<String> {
    mods::icon(plugin).filter(|i| crate::assets::has_icon(i))
}

/// A tile's helper app's name in `Tiles/` and the end of its bundle id.
pub fn tile_id(plugin: &str) -> String {
    plugin.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// A tile's bundle id, whichever folder its app is in: what the Dock,
/// ⌘-Tab, the window reader and the rail know it by.
pub fn bundle_id(plugin: &str) -> String {
    format!("{TILE_PREFIX}{}", tile_id(plugin))
}

/// What every tile's bundle id starts with.
pub const TILE_PREFIX: &str = "dev.irrg.managr.tile.";

/// The mod a tile app shows when it's opened with no arguments (from
/// Spotlight, Finder, Launchpad or the rail): the one its Info.plist
/// names, when its bundle id is that mod's tile's. None for anything else.
pub fn launched_from(bundle_id: Option<&str>, mod_name: Option<&str>) -> Option<String> {
    let (bundle_id, name) = (bundle_id?, mod_name?);
    let plain = !name.is_empty() && name.len() <= 64 && !name.starts_with('.') && !name.contains(['/', '\\']);
    (plain && bundle_id == self::bundle_id(name)).then(|| name.to_string())
}

/// launched_from for this process's own bundle.
pub fn launched() -> Option<String> {
    launched_from(mods::own_info("CFBundleIdentifier").as_deref(), mods::own_info(helper_app::MOD_KEY).as_deref())
}

/// Opened with no arguments, as an app: Managr started first if it isn't
/// running (in the background: only the tile comes forward), then the tile,
/// if its mod is still launchable and on. Otherwise it quits, said in
/// Managr's helpers' log.
pub fn run_launched(plugin: String) {
    if !mods::launchable().iter().any(|(n, _)| *n == plugin) {
        eprintln!("managr: {plugin} doesn't open as a tile now (switched off, or no \"launch\"): quitting");
        return;
    }
    if !crate::pin::is_running(crate::pin::MANAGR)
        && let Some(managr) = mods::helpers_managr()
    {
        // Logging where Managr does when started by hand (CLAUDE.md).
        let _ = std::process::Command::new("open").args(["-g", "--stdout", "/tmp/managr.log", "--stderr", "/tmp/managr.log"]).arg(&managr).spawn();
    }
    run(plugin);
}

/// Runs the tile app for `plugin` (a folder in `mods/`).
pub fn run(plugin: String) {
    // A regular app (GPUI makes it one as launch finishes), though the
    // bundle is an agent: in ⌘-Tab and the Dock while open, with the mod's
    // own icon (its name stays "Managr": ⌘-Tab reads only the bundle's).
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
        // The theme, followed live in this process too.
        crate::ui::watch_theme(cx);
        let title = mods::title(&plugin).unwrap_or_else(|| plugin.clone());
        if let Some(icon) = mods::icon(&plugin) {
            crate::pin::set_icon(&icon);
        }
        // A stack names its own mods; any other tile has the title bar mod
        // first (docs/design/2026-12-23/components.md §4), or, with it
        // switched off, the strip Tile::header draws. Preferences draws its
        // own: its close button sits in its sidebar (§7).
        let own = plugin == mods::PREFERENCES;
        let hosted_by_managr = mods::stack(&plugin).is_none() || mods::is_trusted(&plugin);
        let names = mods::stack(&plugin).unwrap_or_else(|| {
            if mods::is_enabled("titlebar") && !own { vec!["titlebar".to_string(), plugin.clone()] } else { vec![plugin.clone()] }
        });
        let own_chrome = own || names.iter().any(|n| n == "titlebar");
        let uses_herdr = names.iter().any(|n| n.starts_with("herdr:"));
        let children: Vec<Child> = names
            .iter()
            .enumerate()
            .map(|(i, name)| Child {
                name: name.clone(),
                // herdr mods are kept under their own name.
                key: if name.starts_with("herdr:") { name.clone() } else { format!("tile:{i}:{name}") },
                view: None,
            })
            .collect();
        let fixed_size = names.first().and_then(|n| mods::tile_size(n)).or_else(|| mods::tile_size(&plugin));
        let options = WindowOptions {
            // The size its mod.json asks for, else small until it fits.
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                match fixed_size {
                    Some((w, h)) => {
                        // Never taller or wider than the main screen's
                        // visible part, less a margin on each side.
                        let (mw, mh) = crate::pin::screens()
                            .into_iter()
                            .find(|s| s.main)
                            .map_or((f64::MAX, f64::MAX), |s| (s.visible.2 - 2. * SCREEN_MARGIN, s.visible.3 - 2. * SCREEN_MARGIN));
                        size(px(w.min(mw.max(MIN.0 as f64) as f32)), px(h.min(mh.max(MIN.1 as f64) as f32)))
                    }
                    None => size(px(PREFERRED_W), px(320.)),
                },
                cx,
            ))),
            // No macOS title bar: a titlebar mod or the tile draws one. The
            // title stays (unseen): the rail finds tiles by it.
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(format!("Managr · {title}").into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        // Preferences: above every surface and tile of yours while it's
        // the key window (MAN-41).
        let approval = hosted_by_managr && mods::asks_approval(&plugin);
        let handle = cx
            .open_window(options, |window, cx| {
                crate::ui::follow_appearance(window);
                crate::pin::hide_window_buttons(window);
                cx.new(|cx| {
                    if approval {
                        crate::pin::set_approval_level(window, window.is_window_active());
                        cx.observe_window_activation(window, |_: &mut Tile, window, _| crate::pin::set_approval_level(window, window.is_window_active())).detach();
                    }
                    cx.observe_window_appearance(window, |tile: &mut Tile, window, cx| {
                        crate::ui::follow_appearance(window);
                        mods::apply_theme(cx);
                        tile.mods.refresh_all(cx);
                        cx.refresh_windows();
                    })
                    .detach();
                    cx.observe_global::<crate::ui::ThemeChanged>(|tile: &mut Tile, cx| {
                        tile.mods.refresh_all(cx);
                        cx.notify();
                    })
                    .detach();
                    Tile {
                        title,
                        icon: mods::icon(&plugin),
                        children,
                        own_chrome,
                        hosted_by_managr,
                        mods: mods::Mods::new(cx),
                        content: Rc::default(),
                        // A size from mod.json: nothing to fit.
                        sized: fixed_size.is_some(),
                        loaded_at: None,
                    }
                })
            })
            .expect("cannot open the tile window");
        // herdr mods read herdr-app's state: keep it fresh while the tile is up.
        if uses_herdr {
            let (tx, rx) = async_channel::unbounded::<()>();
            std::thread::spawn(move || loop {
                if herdr_compat::poll() && tx.send_blocking(()).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1500));
            });
            cx.spawn(async move |cx| {
                while rx.recv().await.is_ok() {
                    // Every herdr mod in the stack, not just Asks.
                    let refreshed = handle.update(cx, |tile, _, cx| {
                        let herdr: Vec<String> = tile.children.iter().filter(|c| c.name.starts_with("herdr:")).map(|c| c.key.clone()).collect();
                        for key in herdr {
                            tile.mods.refresh(&key, cx);
                        }
                    });
                    if refreshed.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        // `managr shot --mod <plugin>` reaches this window through Managr.
        crate::shot::serve_tile(plugin.clone(), handle.into(), cx);
        // One window per tile process: closing it ends the tile.
        cx.on_window_closed(|_, _| crate::pin::exit_now()).detach();
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_known_by_their_own_bundle_id() {
        // MAN-6: a tile runs as its helper app, `dev.irrg.managr.tile.<id>`,
        // never as Managr's `dev.irrg.managr`: the rail treats it as the app
        // it is (its icon from its bundle, keepable by that id).
        assert_eq!(bundle_id("wifi"), "dev.irrg.managr.tile.wifi");
        assert_eq!(bundle_id("my mod"), "dev.irrg.managr.tile.my-mod");
        assert_ne!(bundle_id("wifi"), crate::pin::MANAGR);
        assert!(bundle_id("wifi").starts_with(TILE_PREFIX));
        // Every tile's app names its mod and carries its icon.
        let spec = spec("wifi", "Wi-Fi", "dev.irrg.managr.tile.wifi", Some("wifi"));
        let plist = helper_app::info_plist(&spec, std::path::Path::new("/Applications/Managr.app"));
        assert_eq!(helper_app::plist_string(&plist, helper_app::MOD_KEY).as_deref(), Some("wifi"));
        assert_eq!(helper_app::plist_string(&plist, "CFBundleIconFile").as_deref(), Some("AppIcon"));
        assert_eq!(helper_app::plist_string(&plist, "CFBundleIdentifier").as_deref(), Some("dev.irrg.managr.tile.wifi"));
    }

    #[test]
    fn an_app_opened_alone_shows_only_its_own_mod() {
        assert_eq!(launched_from(Some("dev.irrg.managr.tile.wifi"), Some("wifi")).as_deref(), Some("wifi"));
        // Another mod's name in its Info.plist, Managr itself, a broker.
        assert_eq!(launched_from(Some("dev.irrg.managr.tile.wifi"), Some("calendar")), None);
        assert_eq!(launched_from(Some("dev.irrg.managr"), Some("wifi")), None);
        assert_eq!(launched_from(Some("dev.irrg.managr.mod.wifi"), Some("wifi")), None);
        assert_eq!(launched_from(None, Some("wifi")), None);
        assert_eq!(launched_from(Some("dev.irrg.managr.tile.wifi"), None), None);
        for odd in ["", ".wifi", "a/b", "..", "a\\b"] {
            assert_eq!(launched_from(Some(&bundle_id(odd)), Some(odd)), None, "{odd:?}");
        }
    }
}
