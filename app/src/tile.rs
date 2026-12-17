//! A plugin as a tile among windows: `Managr --tile <plugin>` opens one
//! ordinary window, titled "Managr · <title>", that hosts the plugin.
//!
//! It runs as its own process because Rift (embedded in the main Managr)
//! never manages windows of its own process. To the main Managr's Rift
//! this is another app's window: a title rule (`title_substring =
//! "Managr · "`) has Rift manage it, floating, so it stays in its space
//! but keeps its own size.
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

use crate::{assets, herdr_compat, mods, palette};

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
    children: Vec<Child>,
    /// The stack brings its own title strip.
    own_chrome: bool,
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
/// The width a tile's plugins are first asked for, and the window's limits.
const PREFERRED_W: f32 = 468.;
const MIN: (f32, f32) = (220., 100.);
/// The tile's own title strip, for stacks without a titlebar mod.
const HEADER: f32 = 28.;

impl Tile {
    fn props(&self, child: &Child, width: f32, height: f32) -> serde_json::Value {
        let size = if child.name == "titlebar" { "titlebar" } else { "card" };
        serde_json::json!({ "place": "tile", "size": size, "width": width, "height": height, "title": self.title })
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
                    .hover(|s| s.bg(p.wash(0.1)))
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
                    None => self.mods.load(&name, &key, props, window, cx),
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
            for i in 0..self.children.len() {
                let props = self.props(&self.children[i], w, h);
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
            .bg(p.column)
            .text_color(p.fg)
            .when(!self.own_chrome, |el| el.child(self.header()))
            .child(if self.sized {
                column.flex_1().min_h_0().into_any_element()
            } else {
                // Measured unconstrained: placed absolutely, it isn't held to
                // the window's starting width.
                div()
                    .relative()
                    .flex_1()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w(px(PREFERRED_W))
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

/// Opens `plugin` as a tile: a new Managr process in tile mode. It lands
/// in the space you're in, where Rift places it.
/// Where tiles and Preferences, opened by Managr, say what went wrong.
pub const SUB_LOG: &str = "/tmp/managr-sub.log";

pub fn open(plugin: &str) {
    let Some(app) = crate::pin::app_bundle() else {
        eprintln!("managr: cannot find Managr.app to open a tile");
        return;
    };
    // Through a helper app of its own, so ⌘-Tab and the Dock (which read
    // only a bundle's name) call it by the mod's title. Else as Managr.
    let launch = helper(plugin, &app).unwrap_or(app);
    let _ = std::process::Command::new("open").args(["-n", "--stdout", SUB_LOG, "--stderr", SUB_LOG]).arg(&launch).args(["--args", "--tile", plugin]).spawn();
}

/// A tile's helper app (`Tiles/<mod>.app` in Application Support): its
/// own name (the mod's title) and bundle id, and as its program a link to
/// Managr's own. Made or brought up to date each time the tile opens.
fn helper(plugin: &str, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    if plugin.is_empty() || plugin.contains('/') || plugin.starts_with('.') {
        return None;
    }
    let title = mods::title(plugin).unwrap_or_else(|| plugin.to_string());
    let id: String = plugin.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    helper_app("Tiles", &id, &title, &format!("dev.irrg.managr.tile.{id}"), false, managr)
}

/// The certificate Managr.app is signed with ("Authority" in codesign's
/// description), or "-" (ad hoc) when it has none.
fn signing_identity(managr: &std::path::Path) -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        std::process::Command::new("codesign")
            .args(["-dvv"])
            .arg(managr)
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .find_map(|l| l.strip_prefix("Authority=").map(String::from))
            })
            .unwrap_or_else(|| "-".into())
    })
    .clone()
}

/// A helper app in Application Support's `dir` (`<folder>.app`), named
/// `title` with bundle id `bundle_id`, running a signed copy of Managr's
/// program: how a tile gets its own name in ⌘-Tab (`Tiles/`), and a mod
/// its own permissions (`brokers/`, `background`: no window or Dock icon).
pub fn helper_app(dir: &str, folder: &str, title: &str, bundle_id: &str, background: bool, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plugin = folder;
    let app = mods::support().join(dir).join(format!("{folder}.app"));
    let kind = if background { "LSBackgroundOnly" } else { "LSUIElement" };
    // One build at a time per helper, whichever process asks (Managr, a
    // tile, two calls at once): two at once copied over each other.
    let _building = crate::pin::lock_file(&mods::support().join(dir).join(format!("{folder}.lock")), true);
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).ok()?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>{bundle_id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>managr</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>{kind}</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>{name} reads and controls apps it shows (Music, browsers).</string>
  <key>NSCalendarsFullAccessUsageDescription</key><string>{name} shows today's events from your calendars.</string>
</dict></plist>
"#,
        name = esc(title)
    );
    // Written (and so signed again) only when it changes.
    let info = app.join("Contents/Info.plist");
    let fresh = std::fs::read_to_string(&info).ok().as_deref() != Some(plist.as_str());
    if fresh {
        std::fs::write(&info, &plist).ok()?;
    }
    // Its own copy of Managr's program, signed for this bundle: a link
    // (symbolic or hard) leaves the process Managr's, or its signature
    // Managr's. A clone (APFS shares the space), made again when Managr's
    // program changes (a new build), then signed ad hoc as a whole bundle.
    let exe = managr.join("Contents/MacOS/managr");
    let copy = macos.join("managr");
    // Beside the bundle, not in it: a signature covers what's inside.
    let _ = std::fs::remove_file(app.join("Contents/managr.stamp"));
    let stamp = app.with_extension("stamp");
    let source = std::fs::metadata(&exe).ok()?;
    let mark = format!("{}:{:?}", source.len(), source.modified().ok());
    let stale = std::fs::read_to_string(&stamp).ok().as_deref() != Some(mark.as_str()) || !copy.is_file();
    if stale || fresh {
        let cloned = !stale || {
            let _ = std::fs::remove_file(&copy);
            std::process::Command::new("cp").arg("-c").arg(&exe).arg(&copy).status().ok()?.success()
        };
        // With Managr's own certificate when it has one: macOS ties what
        // you've allowed to it, so a rebuild (a new copy, signed again)
        // keeps your permissions. Ad hoc otherwise.
        let identity = signing_identity(managr);
        let signed = cloned && std::process::Command::new("codesign").args(["--force", "--sign", &identity]).arg(&app).status().ok()?.success();
        if !signed {
            eprintln!("managr: cannot make the helper app for {plugin}");
            return None;
        }
        let _ = std::fs::write(&stamp, mark);
    }
    Some(app)
}

/// Runs the tile app for `plugin` (a folder in `mods/`).
pub fn run(plugin: String) {
    // A regular app (GPUI makes it one as launch finishes), though the
    // bundle is an agent: in ⌘-Tab and the Dock while open, with the mod's
    // own icon (its name stays "Managr": ⌘-Tab reads only the bundle's).
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
        let title = mods::title(&plugin).unwrap_or_else(|| plugin.clone());
        if let Some(icon) = mods::icon(&plugin) {
            crate::pin::set_icon(&icon);
        }
        let names = mods::stack(&plugin).unwrap_or_else(|| vec![plugin.clone()]);
        let own_chrome = names.iter().any(|n| n == "titlebar");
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
                    Some((w, h)) => size(px(w), px(h)),
                    None => size(px(PREFERRED_W), px(320.)),
                },
                cx,
            ))),
            // No macOS title bar: a titlebar mod or the tile draws one. The
            // title stays (unseen): Rift's rule finds tiles by it.
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(format!("Managr · {title}").into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let handle = cx
            .open_window(options, |window, cx| {
                crate::ui::follow_appearance(window);
                crate::pin::hide_window_buttons(window);
                cx.new(|cx| {
                    cx.observe_window_appearance(window, |tile: &mut Tile, window, cx| {
                        crate::ui::follow_appearance(window);
                        mods::apply_theme(cx);
                        tile.mods.refresh_all(cx);
                        cx.refresh_windows();
                    })
                    .detach();
                    Tile {
                        title,
                        children,
                        own_chrome,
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
        // One window per tile process: closing it ends the tile.
        cx.on_window_closed(|_, _| crate::pin::exit_now()).detach();
        cx.activate(true);
    });
}
