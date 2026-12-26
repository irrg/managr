//! A surface: a mod in a window of its own, over other windows and on every
//! space, with a clear background and nothing drawn by Managr. The mod
//! places and sizes it (`setFrame`), lets clicks through (`ignoreMouse`),
//! and draws everything in it.
//!
//! Surfaces open at launch from `MANAGR_SURFACES` (mod names,
//! comma-separated; where the list lives for good is the Rail-as-a-container
//! work), or from a mod: `openSurface(mod, { frame, props, key })` opens a
//! pop-up (a menu, a popover) and `closeSurface(id)` closes it. A pop-up
//! opened with a key another open one has replaces it; one opened with
//! `fit` sizes its window to what the mod draws (within its screen).

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{
    AnyView, AnyWindowHandle, App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowKind, WindowOptions, div, point, px, size,
};

use crate::{mods, palette, pin, ui};

struct Surface {
    name: String,
    key: String,
    /// What the opener passed, merged into `props()`.
    extra: serde_json::Map<String, serde_json::Value>,
    id: u64,
    mods: mods::Mods,
    /// Opened by a mod of yours (Options::inside_yours).
    inside_yours: bool,
    view: Option<Result<AnyView, String>>,
    /// The window follows the mod's size (`fit`): the last size asked for,
    /// and the window's size when it was asked.
    fit: Option<Fit>,
    fitted: std::rc::Rc<std::cell::Cell<Option<(f64, f64, f64, f64)>>>,
    /// A fitted one is see-through until a frame is drawn at its fitted
    /// size: the first, at its opening height, would show stretched.
    shown: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Surface {
    fn props(&self, window: &Window) -> serde_json::Value {
        let s = window.viewport_size();
        let mut p = self.extra.clone();
        p.insert("place".into(), "surface".into());
        p.insert("size".into(), "card".into());
        p.insert("width".into(), s.width.as_f32().into());
        p.insert("height".into(), s.height.as_f32().into());
        p.insert("surface".into(), self.id.into());
        serde_json::Value::Object(p)
    }
}

impl Render for Surface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let props = self.props(window);
        match &self.view {
            None => {
                let loaded = self.mods.load_under(&self.name, &self.key, props, !self.inside_yours, window, cx);
                match &loaded {
                    Ok(_) if self.fit.is_none() => self.mods.fill(&self.key, cx),
                    Ok(_) => {}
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
        div().size_full().flex().items_start().child(match &self.view {
            // Fitted: drawn at its own size, measured, and the window made
            // that size (its top, bottom or middle staying put).
            Some(Ok(view)) if self.fit.is_some() => {
                let fitted = self.fitted.clone();
                let shown = self.shown.clone();
                let keep = self.fit.unwrap_or(Fit::Start);
                div()
                    .flex_none()
                    .relative()
                    .child(view.clone())
                    .child(
                        gpui::canvas(
                            move |b, window, cx| {
                                let (w, h) = (b.size.width.as_f32() as f64, b.size.height.as_f32() as f64);
                                let vp = window.viewport_size();
                                let (vw, vh) = (vp.width.as_f32() as f64, vp.height.as_f32() as f64);
                                let off = (w - vw).abs() > 0.5 || (h - vh).abs() > 0.5;
                                // Asked again if the window changed since: the
                                // first paint can come before the window is
                                // put at its opening frame, which then undoes
                                // the fit while the content stays the same.
                                if w >= 1. && h >= 1. && off && fitted.get() != Some((w, h, vw, vh)) {
                                    fitted.set(Some((w, h, vw, vh)));
                                    if let Some(native) = pin::native(window) {
                                        // Only while it's still open: a
                                        // closed one's window is gone.
                                        let handle = window.window_handle();
                                        cx.spawn(async move |cx| {
                                            if handle.update(cx, |_, _, _| ()).is_ok() {
                                                pin::resize_keeping(native, w, h, keep);
                                            }
                                        })
                                        .detach();
                                    }
                                }
                                // This frame is at its fitted size: show it.
                                if !off && w >= 1. && !shown.get() {
                                    shown.set(true);
                                    if let Some(native) = pin::native(window) {
                                        pin::set_opaque(native, true);
                                    }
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
            }
            Some(Ok(view)) => view.clone().into_any_element(),
            Some(Err(e)) => div().p_2().text_xs().text_color(p.fg).child(format!("{}: {e}", self.name)).into_any_element(),
            None => div().into_any_element(),
        })
    }
}

/// How a mod asks for a surface.
#[derive(Default)]
pub struct Options {
    /// Where it opens, in points from the main screen's top left.
    pub frame: Option<(f64, f64, f64, f64)>,
    pub props: serde_json::Map<String, serde_json::Value>,
    /// A pop-up with the same key replaces this one.
    pub key: Option<String>,
    /// The window takes the mod's size.
    pub fit: Option<Fit>,
    /// Opened by a mod of yours: a built-in in it runs capped, as inside
    /// any host of yours (MAN-37).
    pub inside_yours: bool,
    /// The mod not trusted now that opened it (None: Managr or a built-in
    /// drawn by Managr). Only that mod may close it (MAN-39).
    pub opener: Option<String>,
}

/// Which end of a fitted surface stays put as it resizes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// Its top: it grows down (`fit: "start"` or `true`).
    Start,
    /// Its bottom: it grows up (`fit: "end"`), as a popover above a bottom
    /// rail does.
    End,
    /// Its middle: it grows both ways and stays on its screen (`fit:
    /// "center"`), as a popover beside its row on a side rail does.
    Center,
}

thread_local! {
    static OPEN: RefCell<HashMap<u64, Opened>> = RefCell::default();
    static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// An open surface: its key, its window, and the mod and props it opened
/// with (to tell an identical request from a new one).
struct Opened {
    key: Option<String>,
    handle: AnyWindowHandle,
    name: String,
    props: serde_json::Map<String, serde_json::Value>,
    /// Options::opener.
    opener: Option<String>,
}

/// Who opened a surface still open: Some(None) for Managr's own,
/// Some(Some(mod)) for a mod not trusted now; None for no such surface.
pub fn opened_by(id: u64) -> Option<Option<String>> {
    OPEN.with_borrow(|open| open.get(&id).map(|o| o.opener.clone()))
}

/// The mod open under `key`, if any.
pub fn open_under(key: &str) -> Option<String> {
    OPEN.with_borrow(|open| open.values().find(|o| o.key.as_deref() == Some(key)).map(|o| o.name.clone()))
}

/// Every open surface (the rail and any pop-ups), oldest first: its id,
/// its mod and its window.
pub fn windows() -> Vec<(u64, String, AnyWindowHandle)> {
    let mut list: Vec<(u64, String, AnyWindowHandle)> = OPEN.with_borrow(|open| open.iter().map(|(id, o)| (*id, o.name.clone(), o.handle)).collect());
    list.sort_by_key(|(id, _, _)| *id);
    list
}

/// Forgets the surface in a window that's closing by itself (its mod
/// called closeWindow()).
pub fn forget_window(window_id: u64) {
    OPEN.with_borrow_mut(|open| open.retain(|_, o| o.handle.window_id().as_u64() != window_id));
    crate::embed::forget_window(window_id);
}

/// Opens the surfaces named in `MANAGR_SURFACES`.
pub fn open_from_env(cx: &mut App) {
    let Ok(list) = std::env::var("MANAGR_SURFACES") else { return };
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        open(name.to_string(), Options::default(), next_id(), cx);
    }
}

/// An id for a surface about to open (handed to the mod that asked, before
/// the window exists).
pub fn next_id() -> u64 {
    NEXT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// Closes a surface. Unknown ids (already closed) are fine.
pub fn close(id: u64, cx: &mut App) {
    if let Some(o) = OPEN.with_borrow_mut(|open| open.remove(&id)) {
        crate::embed::forget_window(o.handle.window_id().as_u64());
        let _ = o.handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// Closes a surface only if `allowed` says so of who opened it
/// (Opened::opener), decided as it closes. Unknown ids do nothing.
pub fn close_if(id: u64, allowed: impl Fn(&Option<String>) -> bool, cx: &mut App) {
    let ok = OPEN.with_borrow(|open| open.get(&id).map(|o| allowed(&o.opener)));
    match ok {
        Some(true) => close(id, cx),
        Some(false) => eprintln!("managr: a mod tried to close surface {id}, which it didn't open"),
        None => {}
    }
}

/// Opens one mod as a surface, as `id`. Without a frame it starts small in
/// the main screen's corner until the mod places it.
pub fn open(name: String, options: Options, id: u64, cx: &mut App) {
    // The same mod with the same props under the same key is open already:
    // it stays as it is (opening it again would flicker). Otherwise the one
    // it replaces goes first.
    if let Some(key) = &options.key {
        let unchanged = OPEN.with_borrow(|open| {
            open.values().find(|o| o.key.as_ref() == Some(key) && o.name == name && o.props == options.props).map(|o| o.handle)
        });
        // Still there (a window gone some other way doesn't count).
        if unchanged.is_some_and(|h| h.update(cx, |_, _, _| ()).is_ok()) {
            return;
        }
        let same: Vec<u64> = OPEN.with_borrow(|open| open.iter().filter(|(_, o)| o.key.as_ref() == Some(key)).map(|(id, _)| *id).collect());
        for old in same {
            close(old, cx);
        }
    }
    let window_options = WindowOptions {
        // Only one that fits what it draws (unseen until then) opens there;
        // others (the drag ghost) came out the wrong size that way, so they
        // open small in the corner and are moved into place.
        window_bounds: Some(WindowBounds::Windowed(match (options.frame, options.fit) {
            (Some((x, y, w, h)), Some(_)) => Bounds::new(point(px(x as f32), px(y as f32)), size(px(w as f32), px(h as f32))),
            _ => Bounds::new(point(px(0.), px(0.)), size(px(200.), px(200.))),
        })),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        titlebar: None,
        kind: WindowKind::PopUp,
        is_movable: false,
        focus: false,
        ..Default::default()
    };
    // One of Managr's approval windows (setup's card), opened by Managr
    // itself: above every surface of yours (MAN-41).
    let approval = options.opener.is_none() && !options.inside_yours && mods::asks_approval(&name);
    let key = format!("surface:{id}:{name}");
    let extra = options.props.clone();
    let asked = options.props;
    let fit = options.fit;
    let inside_yours = options.inside_yours;
    let opened = cx.open_window(window_options, |window, cx| {
        ui::follow_appearance(window);
        // Fitted: unseen until it's drawn at its size (see `shown`).
        if fit.is_some()
            && let Some(native) = pin::native(window)
        {
            pin::set_opaque(native, false);
        }
        cx.new(|cx| {
            cx.observe_window_appearance(window, |s: &mut Surface, window, cx| {
                ui::follow_appearance(window);
                mods::apply_theme(cx);
                s.mods.refresh_all(cx);
                crate::embed::refresh_all(cx);
                cx.notify();
            })
            .detach();
            // The theme changed (ui::watch_theme).
            cx.observe_global::<ui::ThemeChanged>(|s: &mut Surface, cx| {
                s.mods.refresh_all(cx);
                cx.notify();
            })
            .detach();
            Surface { name: name.clone(), key, extra, id, mods: mods::Mods::new(cx), inside_yours, view: None, fit, fitted: Default::default(), shown: Default::default() }
        })
    });
    match opened {
        Ok(handle) => {
            let native = handle
                .update(cx, |_, window, _| {
                    pin::always_on_top(window);
                    if approval {
                        pin::approval_on_top(window);
                    }
                    pin::native(window)
                })
                .ok()
                .flatten();
            if let (Some(native), Some((x, y, w, h))) = (native, options.frame) {
                // Outside GPUI's update, or GPUI misses the size. A fitted
                // one keeps the size it has (its fit may already have run):
                // only its place is set.
                // Only while it's still open (another may replace it first).
                cx.spawn(async move |cx| {
                    if handle.update(cx, |_, _, _| ()).is_err() {
                        return;
                    }
                    match fit {
                        Some(keep) => pin::place_keeping(native, x, y, h, keep),
                        None => pin::set_frame_in(native, x, y, w, h),
                    }
                })
                .detach();
            }
            // One that can't fit (taller than its screen allows) never
            // draws at its fitted size: shown anyway, shortly.
            if let (Some(native), Some(_)) = (native, fit) {
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
                    let still = handle.update(cx, |s, _, _| !s.shown.replace(true)).unwrap_or(false);
                    if still {
                        pin::set_opaque(native, true);
                    }
                })
                .detach();
            }
            OPEN.with_borrow_mut(|open| open.insert(id, Opened { key: options.key, handle: handle.into(), name: name.clone(), props: asked, opener: options.opener }));
        }
        Err(e) => eprintln!("managr: cannot open surface {name}: {e}"),
    }
}
