//! Building blocks the rail, its popovers and Preferences share: rows,
//! switches, lines, the glass's tint, edge and shadow, the tiles behind
//! icons, and the palette following light and dark.

use super::*;

/// Highlights and tiles.
pub(crate) fn raised() -> Hsla {
    p().wash(0.08)
}

/// A wash of the palette's background over Liquid Glass, so text reads on
/// whatever is behind the glass (clear glass over a dark window turns mid
/// gray, which the light palette's text wasn't made for). The glass still
/// shows through.
pub(crate) fn glass_tint(color: Hsla, surface: mods::Surface) -> Hsla {
    color.opacity(surface.tint)
}

/// The bright edge of a glass pane catching light: a thin white line.
pub(crate) fn glass_edge() -> Hsla {
    gpui::hsla(0., 0., 1., if p().dark { 0.18 } else { 0.55 })
}

/// A soft shadow that lifts glass off what's behind it.
pub(crate) fn glass_shadow() -> Vec<gpui::BoxShadow> {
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
pub(crate) fn tile_current() -> Hsla {
    p().wash(0.18)
}

pub(crate) fn tile_hovered() -> Hsla {
    p().wash(0.10)
}

pub(crate) const HIGH: u32 = 0xff6961;
/// What wants you: signal badges, and mods' `theme().alert`.
pub(crate) const ALERT: u32 = 0xe5484d;
/// A signal badge that isn't urgent: dark enough for white text.
pub(crate) const QUIET_BADGE: u32 = 0x636366;

pub(crate) const NORMAL: u32 = 0x64d2ff;

/// A stable color per app, until real app icons.
pub(crate) fn app_color(name: &str) -> Hsla {
    let h = name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    gpui::hsla((h % 360) as f32 / 360., 0.45, 0.42, 1.)
}

pub(crate) fn initials(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>()
}

/// A small on/off switch.
pub(crate) fn switch(on: bool) -> impl IntoElement {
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

/// A rail row whose icon column is `col` wide (the wide rail's is wider; the
/// tile behind the icon fills it, less a margin).
pub(crate) fn row_in(id: SharedString, expanded: bool, col: f32, lit: bool, icon: impl IntoElement, label: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    row_with(id, expanded, col, lit, true, icon, label)
}

/// [`row_in`], choosing whether the tile behind the icon lights when narrow.
/// App icons don't (like the Dock's, they fill their tile); spaces and
/// tiles, drawn as small symbols, do.
pub(crate) fn row_with(id: SharedString, expanded: bool, col: f32, lit: bool, backed: bool, icon: impl IntoElement, label: impl IntoElement) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(tile()))
        .group("rail-row")
        // With labels, the whole row lights (the label is part of the
        // target); without, the tile behind the icon does, like the current one.
        .when(expanded, |el| el.hover(|s| s.bg(tile_hovered())).when(lit, |el| el.bg(tile_current())))
        .child(
            div().w(px(col)).flex().justify_center().flex_none().child(
                div()
                    .relative()
                    .w(px(tile().min(col)))
                    .h(px(tile()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!expanded && backed, |el| el.child(backdrop(lit)))
                    .child(icon),
            ),
        )
        .child(div().flex_1().min_w_0().when(expanded, |el| el.pr(px(LABEL_MARGIN))).when(!expanded, |el| el.opacity(0.)).child(label))
}

/// The size of an app icon's visible shape in its 40 pt tile, and its
/// corners: what spaces, tiles and rail items light up as, so they line up
/// with the app icons around them.
pub(crate) fn icon_body() -> f32 {
    tile() * 0.8
}
pub(crate) fn icon_radius() -> f32 {
    tile() * 0.175
}

/// An app icon's shape inside the rail's icon box, for mods drawn there
/// (`props().icon`): its side, corner radius, and inset from the box's
/// edges. Mods draw their own background in it.
pub(crate) fn icon_props() -> serde_json::Value {
    serde_json::json!({"size": icon_body(), "radius": icon_radius(), "inset": (tile() - icon_body()) / 2.})
}

/// The icon-shaped background behind a tile's symbol: lit (its popover is
/// open) or not, and lighter while its row (group "rail-row") is hovered.
/// Put it first in a `relative` tile, before the symbol.
pub(crate) fn backdrop(lit: bool) -> gpui::Div {
    icon_shape().when(lit, |el| el.bg(tile_current())).group_hover("rail-row", |s| s.bg(tile_hovered()))
}

/// The icon-shaped background, filled: the current space, the focused tile.
pub(crate) fn backdrop_filled() -> gpui::Div {
    icon_shape().bg(tile_current())
}

fn icon_shape() -> gpui::Div {
    let inset = (tile() - icon_body()) / 2.;
    div().absolute().top(px(inset)).left(px(inset)).size(px(icon_body())).rounded(px(icon_radius()))
}

/// An empty label, for rows that never show one.
pub(crate) fn label_placeholder() -> impl IntoElement {
    div()
}

pub(crate) fn group_line_in(width: f32) -> impl IntoElement {
    div().flex_none().my(px(8.)).ml(px(3.)).w(px(width - 2. - 6.)).h(px(1.)).bg(line_color())
}

/// The lines between the rail's groups: the text color, faint, so they read
/// on glass whatever shows through it (a solid gray matches the glass over
/// some wallpapers and disappears).
pub(crate) fn line_color() -> Hsla {
    p().fg.opacity(0.18)
}

/// Picks the palette for the window's current appearance.
pub(crate) fn follow_appearance(window: &gpui::Window) {
    use gpui::WindowAppearance::*;
    palette::set_dark(matches!(window.appearance(), Dark | VibrantDark));
}

/// Records an element's bounds each frame (put it inside, as a child): an
/// absolute canvas over the whole element, drawing nothing.
pub(crate) fn measure(slot: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>) -> impl IntoElement {
    gpui::canvas(move |b, _, _| slot.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
}
