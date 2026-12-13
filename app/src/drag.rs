//! Dragging in the rail: apps (to reorder, pin, or unpin by dragging out),
//! the rail's inner edge (narrow or wide), its ends (its length), and the
//! dividers between its sections (their sizes). The drag types, what
//! follows the pointer, and the rail's drop handling.

use super::*;

/// Resizing one of the rail's scrolling sections by the divider after the
/// pinned apps (`pinned`) or the one before the spaces.
pub(crate) struct ResizeSection {
    pub(crate) pinned: bool,
}

impl Render for ResizeSection {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Resizing the rail's length: dragging its start end (top or left) or its
/// other end.
pub(crate) struct ResizeLength {
    pub(crate) end: bool,
}

impl Render for ResizeLength {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The rail's two groups of apps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Group {
    Pinned,
    Space,
}

/// The rail's inner edge being dragged, to switch width. Draws nothing as
/// it follows the pointer.
#[derive(Clone)]
pub(crate) struct ResizeRail;

impl Render for ResizeRail {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// How far the inner edge is dragged before the rail switches width.
pub(crate) const RESIZE_STEP: f32 = 40.;

/// An app being dragged in the rail.
#[derive(Clone)]
pub(crate) struct DragApp {
    pub(crate) name: String,
    /// The bundle id, or `tile:<plugin>` for a tile.
    pub(crate) bundle: String,
    pub(crate) pinned: bool,
    pub(crate) image: Option<std::sync::Arc<gpui::Image>>,
    /// A tile's icon (a Lucide name), drawn when there's no image.
    pub(crate) icon: Option<String>,
}

impl DragApp {
    pub(crate) fn is_tile(&self) -> bool {
        self.bundle.starts_with("tile:")
    }
}

/// Whether a dragged app is outside the rail now (letting go removes it).
pub(crate) static DRAG_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What follows the pointer while an app is dragged: its icon, and "Remove"
/// once a pinned app is outside the rail.
pub(crate) struct DragGhost {
    pub(crate) app: DragApp,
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

/// A handle on one end of the rail that drags its length: the top or
/// bottom end on a side, the left or right end on the bottom.
pub(crate) fn length_handle(bottom: bool, end: bool) -> impl IntoElement {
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

impl Rail {
    /// A divider between sections that drags to resize them.
    pub(crate) fn divider(&self, pinned: bool, line: gpui::AnyElement) -> gpui::Stateful<gpui::Div> {
        div()
            .id(if pinned { "divider-pinned" } else { "divider-spaces" })
            .flex_none()
            .cursor(if self.at_bottom { gpui::CursorStyle::ResizeLeftRight } else { gpui::CursorStyle::ResizeUpDown })
            .child(line)
            .on_drag(ResizeSection { pinned }, |d, _, _, cx| cx.new(|_| ResizeSection { pinned: d.pinned }))
    }

    /// Puts a dragged app in the gap among this space's apps: unpinned if it
    /// was pinned, and the order saved.
    pub(crate) fn place_space(&mut self, app: &DragApp, index: usize, cx: &mut Context<Self>) {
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
    pub(crate) fn drop_group(&self, group: Group, rows: Vec<gpui::AnyElement>, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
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
    pub(crate) fn place_pinned(&mut self, app: &DragApp, index: usize, cx: &mut Context<Self>) {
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
}
