//! A surface: a mod in a window of its own, over other windows and on every
//! space, with a clear background and nothing drawn by Managr. The
//! mod places and sizes it (`setFrame`), lets clicks through
//! (`ignoreMouse`), and draws everything in it.
//!
//! For now surfaces are opened at launch from `MANAGR_SURFACES` (mod names,
//! comma-separated): `open --env MANAGR_SURFACES=edge-demo Managr.app`.
//! Where the list lives for good is the Rail-as-a-container work.

use gpui::{
    AnyView, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window, WindowBounds,
    WindowKind, WindowOptions, div, point, px, size,
};

use crate::{mods, palette, pin, ui};

struct Surface {
    name: String,
    key: String,
    mods: mods::Mods,
    view: Option<Result<AnyView, String>>,
}

impl Surface {
    fn props(window: &Window) -> serde_json::Value {
        let s = window.viewport_size();
        serde_json::json!({"place": "surface", "size": "card", "width": s.width.as_f32(), "height": s.height.as_f32()})
    }
}

impl Render for Surface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let props = Self::props(window);
        match &self.view {
            None => {
                let loaded = self.mods.load(&self.name, &self.key, props, window, cx);
                match &loaded {
                    Ok(_) => self.mods.fill(&self.key, cx),
                    Err(e) => eprintln!("managr: surface {}: {e}", self.name),
                }
                self.view = Some(loaded);
            }
            // Told its new size when the mod resizes its window.
            Some(_) => {
                self.mods.set_props(&self.key, props, cx);
            }
        }
        let p = palette::p();
        div().size_full().child(match &self.view {
            Some(Ok(view)) => view.clone().into_any_element(),
            Some(Err(e)) => div().p_2().text_xs().text_color(p.fg).child(format!("{}: {e}", self.name)).into_any_element(),
            None => div().into_any_element(),
        })
    }
}

/// Opens the surfaces named in `MANAGR_SURFACES`.
pub fn open_from_env(cx: &mut App) {
    let Ok(list) = std::env::var("MANAGR_SURFACES") else { return };
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        open(name, cx);
    }
}

/// Opens one mod as a surface. It starts small in the main screen's corner
/// until the mod places it.
pub fn open(name: &str, cx: &mut App) {
    let name = name.to_string();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(200.), px(200.))))),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        titlebar: None,
        kind: WindowKind::PopUp,
        is_movable: false,
        focus: false,
        ..Default::default()
    };
    let key = format!("surface:{name}");
    let opened = cx.open_window(options, |window, cx| {
        ui::follow_appearance(window);
        cx.new(|cx| {
            cx.observe_window_appearance(window, |s: &mut Surface, window, cx| {
                ui::follow_appearance(window);
                mods::apply_theme(cx);
                s.mods.refresh_all(cx);
                cx.notify();
            })
            .detach();
            Surface { name: name.clone(), key, mods: mods::Mods::new(cx), view: None }
        })
    });
    match opened {
        Ok(handle) => {
            let _ = handle.update(cx, |_, window, _| pin::always_on_top(window));
        }
        Err(e) => eprintln!("managr: cannot open surface {name}: {e}"),
    }
}
