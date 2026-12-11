//! A plugin as a tile among windows: `Sidestep --tile <plugin>` opens one
//! ordinary window, titled "Sidestep · <title>", that hosts the plugin.
//!
//! It runs as its own process because Rift (embedded in the main Sidestep)
//! never manages windows of its own process. To the main Sidestep's Rift
//! this is another app's window, tiled like any other: a title rule
//! (`title_substring = "Sidestep · "`) exempts it from the rule that ignores
//! Sidestep's rail.

use gpui::{AnyView, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions, div, px, size};

use crate::{assets, palette, widgets};

struct Tile {
    plugin: String,
    widgets: widgets::Widgets,
    view: Option<Result<AnyView, String>>,
}

const KEY: &str = "tile";

impl Render for Tile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = window.viewport_size();
        let props = serde_json::json!({
            "place": "tile", "size": "card",
            "width": s.width.as_f32(), "height": s.height.as_f32(),
        });
        if self.view.is_none() {
            let loaded = self.widgets.load(&self.plugin, KEY, props, window, cx);
            // A tile fills its window, unlike a popover that fits its plugin.
            self.widgets.fill(KEY, cx);
            self.view = Some(loaded);
        } else {
            // Resized (by Rift, or by hand): tell the plugin.
            self.widgets.set_props(KEY, props, cx);
        }
        let p = palette::p();
        div()
            .size_full()
            .bg(p.column)
            .text_color(p.fg)
            .child(match self.view.clone() {
                Some(Ok(view)) => view.into_any_element(),
                Some(Err(e)) => div().p_4().text_sm().text_color(p.dim).child(e).into_any_element(),
                None => div().into_any_element(),
            })
    }
}

/// Opens `plugin` as a tile: a new Sidestep process in tile mode. It lands
/// in the space you're in, where Rift tiles it.
pub fn open(plugin: &str) {
    // This app's bundle, found from the running executable.
    let Some(app) = std::env::current_exe().ok().and_then(|exe| exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(|a| a.to_path_buf())) else {
        eprintln!("sidestep: cannot find Sidestep.app to open a tile");
        return;
    };
    let _ = std::process::Command::new("open").arg("-n").arg(&app).args(["--args", "--tile", plugin]).spawn();
}

/// Runs the tile app for `plugin` (a folder in `widgets/`).
pub fn run(plugin: String) {
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        let title = widgets::title(&plugin).unwrap_or_else(|| plugin.clone());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(420.), px(320.)), cx))),
            titlebar: Some(gpui::TitlebarOptions { title: Some(format!("Sidestep · {title}").into()), ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            crate::follow_appearance(window);
            cx.new(|cx| {
                cx.observe_window_appearance(window, |_, window, cx| {
                    crate::follow_appearance(window);
                    widgets::apply_theme(cx);
                    cx.refresh_windows();
                })
                .detach();
                Tile { plugin, widgets: widgets::Widgets::new(cx), view: None }
            })
        })
        .expect("cannot open the tile window");
        // One window per tile process: closing it ends the tile.
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
