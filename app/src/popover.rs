//! Popovers: the card beside the rail when you hover a row (above it, on
//! the bottom edge). What a popover shows, which mod draws in it, where it
//! sits, and hovering and opening.

use super::*;

/// What a popover shows.
#[derive(Clone, PartialEq)]
pub(crate) enum Pop {
    /// Just a name (and a hint, like a shortcut).
    Tag { key: String, title: String, hint: Option<String> },
    Herdr,
    /// An app's windows, or a browser's tabs.
    App { name: String, bundle: Option<String> },
    /// An app's right-click menu.
    Menu { name: String, bundle: String, pinned: bool, running: bool },
    /// A tile's right-click menu.
    TileMenu { title: String, pid: i32 },
    /// A rail item (a mod with no app, like Trash): its card, or its title.
    Item { name: String },
}

/// A row's place along the rail, for lining a popover up with it: its top
/// and height on a side, its left and width on the bottom.
pub(crate) fn along(bottom: bool, b: Bounds<Pixels>) -> (f32, f32) {
    if bottom {
        (b.origin.x.as_f32(), b.size.width.as_f32())
    } else {
        (b.origin.y.as_f32(), b.size.height.as_f32())
    }
}

/// Where the popover's card goes, worked out in `render` for this frame.
#[derive(Clone, Copy)]
pub(crate) struct CardPlace {
    pub(crate) win_w: f32,
    pub(crate) win_h: f32,
    pub(crate) rail_x: f32,
    pub(crate) rail_y: f32,
    pub(crate) rail_w: f32,
    pub(crate) at_bottom: bool,
    pub(crate) right: bool,
    /// The middle of the hovered row, along the rail.
    pub(crate) anchor_mid: f32,
    /// The card's width last frame (a title-only card is as wide as its text).
    pub(crate) last_w: Option<f32>,
    pub(crate) pop_glass: bool,
    pub(crate) pop_surface: mods::Surface,
    /// The wide rail (names beside icons).
    pub(crate) expanded: bool,
}

impl Rail {
    /// The popover's mod, loaded the first time its popover opens: an app's
    /// own (or the window preview), herdr's Asks for Herdr, a rail item's
    /// card. Opening the popover (or a new window) redraws it. With the
    /// mod's own surface, if it has one.
    pub(crate) fn popover_widget(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Option<Result<gpui::AnyView, String>>, Option<mods::Surface>) {
        // An app's widget, loaded the first time its popover opens.
        // An app with one window and no widget of its own gets a preview.
        let (widget_name, target) = match self.popover.clone() {
            Some(Pop::App { name, bundle }) => self.widget_for(&name, bundle.as_deref()),
            // herdr's Asks panel, when it's installed and has something
            // waiting (its empty state is only noise here).
            Some(Pop::Herdr) if herdr_compat::mod_dir("asks").is_some() && herdr_compat::asks_waiting() => {
                (Some("herdr:asks".to_string()), None)
            }
            // A rail item's card, unless it has none (just its title).
            Some(Pop::Item { name }) if mods::has_card(&name) => (Some(name), None),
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
                    eprintln!("managr: widget {name}: {e}");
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
        (widget, widget_surface)
    }

    /// The popover's card for `pop`: its title (and hint), and what's in
    /// it, placed beside the rail at the hovered row (above it, on the
    /// bottom). None when it would only repeat a name the wide rail shows.
    /// Records where the card's top lands in `card_top`, for the glass.
    pub(crate) fn popover_card(
        &mut self,
        pop: Pop,
        place: &CardPlace,
        widget: Option<Result<gpui::AnyView, String>>,
        widget_surface: Option<mods::Surface>,
        card_top: &Cell<Option<f32>>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let CardPlace { win_w, win_h, rail_x, rail_y, rail_w, at_bottom, right, anchor_mid, last_w, pop_glass, pop_surface, expanded } = *place;
        let (title, hint): (String, Option<String>) = match &pop {
            Pop::Tag { title, hint, .. } => (title.clone(), hint.clone()),
            Pop::Herdr => {
                let n = self.agents.iter().filter(|a| a.is_agent).count();
                let hint = if n == 0 { format!("{} terminals", self.agents.len()) } else { format!("{n} {}", if n == 1 { "agent" } else { "agents" }) };
                ("Herdr".into(), Some(hint))
            }
            Pop::Menu { name, .. } => (name.clone(), None),
            Pop::TileMenu { title, .. } => (title.clone(), None),
            Pop::Item { name } => (mods::title(name).unwrap_or_else(|| name.clone()), None),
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
                    .child(div().flex_none().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).child(title))
                    .when_some(window_title, |el, w| {
                        el.child(div().flex_none().text_color(p().dim).child("·"))
                            .child(div().min_w_0().truncate().text_color(p().muted).child(w))
                    }),
            )
            .when_some(hint, |el, h| el.child(div().text_xs().text_color(p().muted).child(h)));
        // About an app, whose name the wide rail already shows beside it.
        let names_app = matches!(&pop, Pop::App { .. } | Pop::Herdr) || matches!(&pop, Pop::Tag { key, .. } if key.starts_with("app-"));
        let body: Vec<gpui::AnyElement> = match pop {
            Pop::Tag { .. } => Vec::new(),
            Pop::Herdr => {
                // A line between the agents and the plain terminals.
                let split = self.agents.iter().position(|a| !a.is_agent).filter(|&i| i > 0);
                // Signals sent from herdr's terminals first, then herdr's
                // Asks panel, when installed.
                let mut rows: Vec<gpui::AnyElement> =
                    items::signals(&crate::bus::for_app("dev.herdr.app")).into_iter().map(|i| self.item_row(i, cx)).collect();
                match widget {
                    Some(Ok(view)) => rows.push(div().px_2().pb_1().child(view).into_any_element()),
                    Some(Err(e)) => rows.push(div().px_3().py_1().text_xs().text_color(p().dim).child(e).into_any_element()),
                    None => {}
                }
                for (i, item) in items::agents(&self.agents).into_iter().enumerate() {
                    if Some(i) == split {
                        rows.push(div().mx_3().my_1().h(px(1.)).bg(p().border).into_any_element());
                    }
                    rows.push(self.item_row(item, cx));
                }
                rows
            }
            Pop::TileMenu { pid, .. } => items::tile_menu(pid).into_iter().map(|i| self.item_row(i, cx)).collect(),
            // A rail item's card, drawn by its mod.
            Pop::Item { .. } => match widget {
                Some(Ok(view)) => vec![div().id("popover-widget").child(view).into_any_element()],
                Some(Err(e)) => vec![div().px_3().py_1().text_xs().text_color(p().dim).child(e).into_any_element()],
                None => Vec::new(),
            },
            Pop::Menu { name, bundle, pinned: _, running } => {
                let pid = self.workspaces.iter().flat_map(|w| &w.windows).find(|x| x.bundle_id.as_deref() == Some(bundle.as_str())).map(|x| x.id.pid);
                let windows = items::windows(&name, &self.workspaces, &self.spaces, pid.and_then(pin::front_window_of));
                // Only a plugin of its own can be a tile (not the window picture).
                let tile = mods::for_app(&bundle, mods::Place::Popover).filter(|p| p != mods::WINDOW);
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
                // Pinned on all spaces or to one; shown on all spaces pinned or not.
                let pinned_all = self.pinned_apps.iter().any(|a| a.bundle == bundle);
                let pinned = pinned_all || moves.assigned.is_some();
                let everywhere = pinned_all || self.all_spaces.contains(&bundle);
                items::app_menu(&name, &bundle, windows, pinned, everywhere, running, tile, moves).into_iter().map(|i| self.item_row(i, cx)).collect()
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
                // What wants you in this app comes first.
                let signals = bundle.as_deref().map(crate::bus::for_app).unwrap_or_default();
                let mut first: Vec<gpui::AnyElement> = items::signals(&signals).into_iter().map(|i| self.item_row(i, cx)).collect();
                first.extend(rows);
                first
            }
        };
        // With names beside the icons, a card holding only the app's
        // name would repeat it: none.
        if expanded && names_app && body.is_empty() {
            return None;
        }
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
        // Nothing but a title: as wide as the title, not a full card.
        let compact = body.is_empty();
        let card_w = if compact { last_w.unwrap_or(120.).min(POPOVER) } else { POPOVER };
        let left = if at_bottom {
            Some((anchor_mid - card_w / 2.).clamp(8., (win_w - card_w - 8.).max(8.)))
        } else if right {
            // Its right edge beside the rail, whatever its width.
            None
        } else {
            Some(rail_x + rail_w + POPOVER_GAP)
        };
        // On Liquid Glass the card itself is clear; without it, solid.
        let fill = if pop_glass { glass_tint(p().column, pop_surface) } else { p().column };
        Some(div()
            .id("popover")
            .absolute()
            .when_some(left, |el, l| el.left(px(l)))
            .when(left.is_none(), |el| el.right(px(win_w - rail_x + POPOVER_GAP)))
            .when(at_bottom, |el| el.bottom(px(win_h - rail_y + POPOVER_GAP)))
            .when(!at_bottom, |el| el.top(px(top)))
            .when(!compact, |el| el.w(px(POPOVER)))
            .when(compact, |el| el.max_w(px(POPOVER)))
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
            .into_any_element())
    }
}

impl Rail {
    /// The pointer came to rest on a row: open its popover after the hover
    /// delay, or at once if one is already open.
    pub(crate) fn hover(&mut self, pop: Option<Pop>, y: f32, cx: &mut Context<Self>) {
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
    pub(crate) fn open(&mut self, pop: Option<Pop>, cx: &mut Context<Self>) {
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
                                Err(e) => eprintln!("managr: cannot read tabs of {bundle}: {e}"),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
        }
        // Another popover (or none): the last one's size no longer applies.
        if pop != self.popover {
            self.popover_bounds.set(None);
        }
        self.popover = pop;
    }

    pub(crate) fn close_popover(&mut self) {
        self.popover = None;
        self.popover_bounds.set(None);
        self.pending = None;
    }

    /// Makes a row open `pop` on hover. The popover lines up with the row's
    /// own position, measured as it is drawn.
    pub(crate) fn hoverable(&self, row: gpui::Stateful<gpui::Div>, pop: Option<Pop>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        self.hoverable_with_menu(row, pop, None, cx)
    }

    /// As [`Self::hoverable`], and a right-click opens `menu` at the row.
    pub(crate) fn hoverable_with_menu(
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
                    rail.hovered_at = y;
                    rail.hover(pop.clone(), y, cx);
                }
            }))
    }

    /// The widget an app's popover shows: its own, else a preview when it has
    /// exactly one window (with that window, for the preview).
    pub(crate) fn widget_for(&self, name: &str, bundle: Option<&str>) -> (Option<String>, Option<mods::Target>) {
        // No mod for this app's popover (the popover's routes say "none",
        // as for browsers): the window or tab list.
        let Some(plugin) = bundle.and_then(|b| mods::for_app(b, mods::Place::Popover)) else {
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
        // The window picture needs a window; other plugins don't. Off in
        // the window mod's settings (`preview`), apps get their window list.
        if plugin == mods::WINDOW && (target.is_none() || settings::get("window", "preview").and_then(|v| v.as_bool()) == Some(false)) {
            return (None, None);
        }
        (Some(plugin), target)
    }

    /// What clicking an icon does, for the popover showing it: show the app's
    /// window, or switch to the space.
    pub(crate) fn open_action(&self, pop: &Pop) -> Option<items::Do> {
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

    /// An item drawn as a row: its glyph, title and subtitle, and a switch
    /// for on/off items. A click runs its main action.
    pub(crate) fn item_row(&self, item: items::Item, cx: &mut Context<Self>) -> gpui::AnyElement {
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
        // An item that can be dismissed (a signal) shows × at its end.
        let dismiss = item.actions.iter().skip(1).find(|a| a.label == "Dismiss").map(|a| a.run.clone());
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
            .when_some(dismiss, |el, dismiss| {
                el.child(
                    div()
                        .id(SharedString::from(format!("{}-dismiss", item.id)))
                        .flex_none()
                        .px_1()
                        .text_color(p().dim)
                        .hover(|s| s.text_color(p().fg))
                        .child("×")
                        .on_click(cx.listener(move |rail, _, _, cx| {
                            cx.stop_propagation();
                            rail.run(&dismiss, cx);
                        })),
                )
            })
            .when_some(action, |el, action| el.on_click(cx.listener(move |rail, _, _, cx| rail.run(&action, cx))))
            .into_any_element()
    }
}
