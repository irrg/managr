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
            let room = if self.at_bottom { div().w(px(tile())).h(px(tile())) } else { div().h(px(tile())) };
            rows.insert(i.min(rows.len()), room.flex_none().into_any_element());
        }
        let bottom = self.at_bottom;
        let rows: Vec<gpui::AnyElement> =
            // On the bottom each row is one icon wide (its hidden label
            // shrinks to nothing), with nothing clipped: the dot sits below.
            if bottom { rows.into_iter().map(|r| div().flex_none().w(px(tile())).child(r).into_any_element()).collect() } else { rows };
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
            .gap(px(gap()))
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

impl Rail {
    /// A divider dragged: the section before it (pinned apps) or after it
    /// (spaces) grows or shrinks, by rows' worth, down to one row and up to
    /// all of them.
    pub(crate) fn on_section_drag(&mut self, e: &gpui::DragMoveEvent<ResizeSection>, _window: &mut Window, cx: &mut Context<Self>) {
        let pinned = e.drag(cx).pinned;
        let a = if self.at_bottom { e.event.position.x.as_f32() } else { e.event.position.y.as_f32() };
        let pitch = self.pitch();
        let count = if pinned { self.pinned_apps.len() } else { self.workspaces.len() };
        let natural = pitch * count.max(1) as f32;
        let current = (if pinned { self.pinned_size } else { self.spaces_size }).unwrap_or(natural).min(natural);
        let (from, start) = *self.section_from.get_or_insert((a, current));
        let size = section_size(pinned, from, start, a, pitch, natural);
        let (field, key) = if pinned { (&mut self.pinned_size, "pinned_size") } else { (&mut self.spaces_size, "spaces_size") };
        if *field != size {
            *field = size;
            settings::set(SECTIONS_BLOCK, key, size.map_or(serde_json::Value::Null, |v| serde_json::Value::from(v as f64)));
            cx.notify();
        }
    }

    /// An end dragged: the rail's length, from the end(s) it's free to grow
    /// from.
    pub(crate) fn on_length_drag(&mut self, e: &gpui::DragMoveEvent<ResizeLength>, window: &mut Window, cx: &mut Context<Self>) {
        let end = e.drag(cx).end;
        let win = window.viewport_size();
        let (x, y, w, h) = self.rect(win);
        let (a, start, len, avail) = if self.at_bottom {
            (e.event.position.x.as_f32(), x, w, win.width.as_f32() - 2. * self.margin)
        } else {
            (e.event.position.y.as_f32(), y, h, win.height.as_f32() - 2. * self.margin)
        };
        let Some(length) = dragged_length(self.anchor, end, a, start, len, avail) else { return };
        if length != self.length {
            self.run(&items::Do::SetLength(length), cx);
        }
    }

    /// The inner edge dragged (the top edge on the bottom): the icons grow
    /// or shrink a step at a time; on a side, past the largest size the
    /// rail goes wide, and back in, narrow again. Measured from where the
    /// drag started, and the size then.
    pub(crate) fn on_width_drag(&mut self, e: &gpui::DragMoveEvent<ResizeRail>, _window: &mut Window, cx: &mut Context<Self>) {
        let a = if self.at_bottom { e.event.position.y.as_f32() } else { e.event.position.x.as_f32() };
        let (from, start) = *self.resize_from.get_or_insert((a, self.icon_size));
        // Outward is toward the screen's middle.
        let outward = if self.at_bottom || self.right { from - a } else { a - from };
        match resized(start, outward, self.pinned, !self.at_bottom) {
            Some(Resize::Size(size)) if size != self.icon_size => self.run(&items::Do::SetIconSize(size), cx),
            Some(Resize::Width(width)) => {
                // A new start: the drag goes on from the new width.
                self.resize_from = Some((a, self.icon_size));
                self.run(&items::Do::SetRailWidth(width), cx);
            }
            _ => {}
        }
    }

    /// An app dragged: whether it's outside the rail (letting go removes a
    /// pinned one), and which gap in which group it would drop into.
    pub(crate) fn on_app_drag(&mut self, e: &gpui::DragMoveEvent<DragApp>, window: &mut Window, cx: &mut Context<Self>) {
        let (rail_x, rail_y, rail_w, _) = self.rect(window.viewport_size());
        // Past the rail's inner edge, toward the screen's middle.
        let (x, y) = (e.event.position.x.as_f32(), e.event.position.y.as_f32());
        let out = dragged_out(self.at_bottom, self.right, (rail_x, rail_y, rail_w), (x, y));
        if self.popover.is_some() {
            self.close_popover();
            cx.notify();
        }
        if DRAG_OUT.swap(out, std::sync::atomic::Ordering::Relaxed) != out {
            window.refresh();
        }
        let app = e.drag(cx).clone();
        // Over a group of apps: which gap the pointer is nearest.
        let pos = e.event.position;
        let at_bottom = self.at_bottom;
        let gap = |b: Option<Bounds<Pixels>>, shown: usize| {
            b.and_then(|b| {
                let group = (b.origin.x.as_f32(), b.origin.y.as_f32(), b.size.width.as_f32(), b.size.height.as_f32());
                drop_slot(at_bottom, (rail_x, rail_y, rail_w), group, (pos.x.as_f32(), pos.y.as_f32()), shown)
            })
        };
        let pinned_shown = self.pinned_apps.iter().filter(|a| a.bundle != app.bundle).count();
        let space_shown = self.space_shown.iter().filter(|b| **b != app.bundle).count();
        let at = gap(self.pinned_box.get(), pinned_shown)
            .map(|i| (Group::Pinned, i))
            .or_else(|| gap(self.space_box.get(), space_shown).map(|i| (Group::Space, i)));
        let lifted = self.dragging.is_none();
        if at != self.drop_at || lifted {
            self.drop_at = at;
            cx.notify();
        }
        self.dragging = Some(app);
    }

    /// Let go outside the rail: a pinned app dragged out is unpinned.
    pub(crate) fn on_release_outside(&mut self, _: &gpui::MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.drop_at = None;
        self.section_from = None;
        cx.notify();
        if let Some(app) = self.dragging.take()
            && app.pinned
            && DRAG_OUT.swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            self.run(&items::Do::Forget(app.bundle), cx);
        }
    }

    /// Let go on the rail away from a drop target: the app goes back to its
    /// place, and any resize ends.
    pub(crate) fn on_release(&mut self, _: &gpui::MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        // Let go anywhere else: the app goes back to its place.
        if self.dragging.take().is_some() || self.drop_at.take().is_some() {
            cx.notify();
        }
        self.resize_from = None;
        self.section_from = None;
        DRAG_OUT.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    }

/// The settings block section sizes are saved in.
const SECTIONS_BLOCK: &str = "rail";

/// How far past the rail's inner edge (toward the screen's middle) a
/// dragged app counts as out of the rail.
const OUT_BY: f32 = 24.;

/// Slack around a group of apps that still counts as over it.
const GROUP_SLACK: f32 = 18.;

/// A section's size with its divider dragged from `from` to `a` (along the
/// rail), the section `start` big then: the pinned apps grow as their
/// divider moves on, the spaces as theirs moves back. At least one row
/// (`pitch`); at all of them (`natural`) or more, None: it fits its contents.
pub(crate) fn section_size(pinned: bool, from: f32, start: f32, a: f32, pitch: f32, natural: f32) -> Option<f32> {
    let want = if pinned { start + (a - from) } else { start - (a - from) };
    if want >= natural - 1. { None } else { Some(want.max(pitch).round()) }
}

/// The rail's length with one end dragged to `a` (along the rail), the rail
/// running from `start` for `len`, `avail` long at most. A rail at its
/// start only grows from its end, at its end only from its start, centered
/// from both. None: that end doesn't move it. Some(None): it fills the edge.
pub(crate) fn dragged_length(position: items::Anchor, end: bool, a: f32, start: f32, len: f32, avail: f32) -> Option<Option<f32>> {
    let middle = start + len / 2.;
    let want = match (position, end) {
        (items::Anchor::Start, true) => a - start,
        (items::Anchor::End, false) => start + len - a,
        (items::Anchor::Center, true) => 2. * (a - middle),
        (items::Anchor::Center, false) => 2. * (middle - a),
        _ => return None,
    };
    // In whole icons (one icon and its gap per step) from the length it has,
    // so the rail grows and shrinks an app at a time.
    let pitch = tile() + gap();
    let snapped = len + ((want - len) / pitch).round() * pitch;
    Some(if want >= avail - 2. { None } else { Some(snapped.max(MIN_LENGTH).round()) })
}

/// What dragging the rail's inner edge asks for.
#[derive(Debug, PartialEq)]
pub(crate) enum Resize {
    Size(f32),
    Width(items::RailWidth),
}

/// The rail's inner edge dragged `outward` (toward the screen's middle;
/// negative is back) from icon size `start`: the size whose rail reaches
/// that far, a step at a time. Narrow and allowed to (`can_widen`, on a
/// side): wide once dragged RESIZE_STEP past the largest size. Wide: narrow
/// again once dragged RESIZE_STEP back in.
pub(crate) fn resized(start: f32, outward: f32, wide: bool, can_widen: bool) -> Option<Resize> {
    if wide {
        return (outward < -RESIZE_STEP).then_some(Resize::Width(items::RailWidth::Narrow));
    }
    let reach = rail_for(start) + outward;
    if can_widen && reach > rail_for(MAX_ICON) + RESIZE_STEP {
        return Some(Resize::Width(items::RailWidth::Wide));
    }
    Some(Resize::Size(snap_icon(reach / rail_for(STANDARD_ICON) * STANDARD_ICON)))
}

/// Whether a dragged app at `pos` is out of the rail (`rail`: x, y, width):
/// past its inner edge by OUT_BY, toward the screen's middle.
pub(crate) fn dragged_out(at_bottom: bool, right: bool, rail: (f32, f32, f32), pos: (f32, f32)) -> bool {
    let (rail_x, rail_y, rail_w) = rail;
    let (x, y) = pos;
    if at_bottom {
        y < rail_y - OUT_BY
    } else if right {
        x < rail_x - OUT_BY
    } else {
        x > rail_x + rail_w + OUT_BY
    }
}

/// Where in a group of apps (`group`: x, y, width, height, as drawn) a
/// dragged app at `pos` would land: the nearest gap between rows (a row
/// every row_h() on a side, every tile() + gap() on the bottom), from 0 to `shown`.
/// None when the pointer isn't over the group (or the rail, across it).
pub(crate) fn drop_slot(at_bottom: bool, rail: (f32, f32, f32), group: (f32, f32, f32, f32), pos: (f32, f32), shown: usize) -> Option<usize> {
    let (rail_x, rail_y, rail_w) = rail;
    let (gx, gy, gw, gh) = group;
    let (x, y) = pos;
    let (over, offset, pitch) = if at_bottom {
        ((rail_y..rail_y + placement::rail()).contains(&y) && (gx - GROUP_SLACK..gx + gw + GROUP_SLACK).contains(&x), x - gx, tile() + gap())
    } else {
        ((rail_x..rail_x + rail_w).contains(&x) && (gy - GROUP_SLACK..gy + gh + GROUP_SLACK).contains(&y), y - gy, row_h())
    };
    over.then(|| ((offset / pitch).round().max(0.) as usize).min(shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dividers_resize_their_section_by_rows() {
        // Pinned apps: 4 rows of 40 = 160. Dragging the divider down grows them.
        assert_eq!(section_size(true, 100., 80., 130., 40., 160.), Some(110.));
        // Never under one row; at all of them, back to fitting.
        assert_eq!(section_size(true, 100., 80., 0., 40., 160.), Some(40.));
        assert_eq!(section_size(true, 100., 80., 200., 40., 160.), None);
        // Spaces sit below their divider: dragging it up grows them.
        assert_eq!(section_size(false, 100., 80., 70., 40., 160.), Some(110.));
    }

    #[test]
    fn the_free_end_sets_the_length() {
        use items::Anchor::*;
        // A rail at the top (start 5, 300 long): its bottom end drags.
        assert_eq!(dragged_length(Start, true, 405., 5., 300., 890.), Some(Some(384.)));
        // Its top end doesn't move it.
        assert_eq!(dragged_length(Start, false, 100., 5., 300., 890.), None);
        // At the bottom: the top end drags, the length grows upward.
        assert_eq!(dragged_length(End, false, 495., 595., 300., 890.), Some(Some(384.)));
        // Centered: either end, both ways at once.
        assert_eq!(dragged_length(Center, true, 700., 300., 300., 890.), Some(Some(510.)));
        // Too short: the shortest. Past the edge: fill it.
        assert_eq!(dragged_length(Start, true, 10., 5., 300., 890.), Some(Some(MIN_LENGTH)));
        assert_eq!(dragged_length(Start, true, 2000., 5., 300., 890.), Some(None));
    }

    #[test]
    fn the_inner_edge_resizes_icons_then_goes_wide() {
        use items::RailWidth::*;
        // A little: the same size. A step's worth: one step bigger or smaller.
        assert_eq!(resized(40., 2., false, true), Some(Resize::Size(40.)));
        assert_eq!(resized(40., 6., false, true), Some(Resize::Size(44.)));
        assert_eq!(resized(40., -6., false, true), Some(Resize::Size(36.)));
        // Never past the range.
        assert_eq!(resized(40., -200., false, true), Some(Resize::Size(MIN_ICON)));
        assert_eq!(resized(40., 60., false, true), Some(Resize::Size(MAX_ICON)));
        // Well past the largest, on a side: wide. On the bottom: no wide.
        assert_eq!(resized(40., 200., false, true), Some(Resize::Width(Wide)));
        assert_eq!(resized(40., 200., false, false), Some(Resize::Size(MAX_ICON)));
        // Wide: back in a step goes narrow; out does nothing.
        assert_eq!(resized(40., -RESIZE_STEP - 1., true, true), Some(Resize::Width(Narrow)));
        assert_eq!(resized(40., 100., true, true), None);
    }

    #[test]
    fn out_is_past_the_inner_edge_toward_the_middle() {
        // Right rail at x 300: out means left of 276.
        assert!(dragged_out(false, true, (300., 5., 56.), (270., 100.)));
        assert!(!dragged_out(false, true, (300., 5., 56.), (290., 100.)));
        // Left rail at x 5, 56 wide: out means right of 85.
        assert!(dragged_out(false, false, (5., 5., 56.), (90., 100.)));
        // Bottom rail at y 500: out means above 476.
        assert!(dragged_out(true, false, (5., 500., 900.), (100., 470.)));
        assert!(!dragged_out(true, false, (5., 500., 900.), (100., 490.)));
    }

    #[test]
    fn drops_land_in_the_nearest_gap() {
        let rail = (300., 5., 56.);
        let group = (300., 100., 56., 120.); // three rows of 40
        // Near the top: before the first; between rows 1 and 2: index 1.
        assert_eq!(drop_slot(false, rail, group, (320., 105.), 3), Some(0));
        assert_eq!(drop_slot(false, rail, group, (320., 142.), 3), Some(1));
        // Past the end: after the last, never beyond.
        assert_eq!(drop_slot(false, rail, group, (320., 235.), 3), Some(3));
        // Off the rail, or far from the group: nowhere.
        assert_eq!(drop_slot(false, rail, group, (200., 140.), 3), None);
        assert_eq!(drop_slot(false, rail, group, (320., 400.), 3), None);
        // On the bottom: by x, an icon every tile() + gap().
        let bottom = (5., 500., 900.);
        let row = (100., 508., 3. * (tile() + gap()), 40.);
        assert_eq!(drop_slot(true, bottom, row, (100. + tile() + 5., 520.), 3), Some(1));
    }

    #[test]
    fn section_sizes_are_saved_in_the_rails_block() {
        let file = crate::settings::scratch("sections", "{}");
        settings::set(SECTIONS_BLOCK, "pinned_size", serde_json::Value::from(120.));
        assert_eq!(saved_size("pinned_size"), Some(120.));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
