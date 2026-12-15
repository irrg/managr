//! Where the rail sits: its sizes, its settings in the rail's block of
//! settings.json (edge, position, length, spacing, width, hidden,
//! auto-hide, section sizes, items), its rectangle in its window, and the
//! room Rift keeps for it.

use super::*;

/// The icon size: each icon's tile, in points. `icon_size` in the rail's
/// settings, between MIN_ICON and MAX_ICON in ICON_STEP steps; wide (with
/// labels) always STANDARD_ICON. Everything on the rail is sized from it.
pub(crate) const STANDARD_ICON: f32 = 40.;
pub(crate) const MIN_ICON: f32 = 32.;
pub(crate) const MAX_ICON: f32 = 64.;
pub(crate) const ICON_STEP: f32 = 4.;

thread_local! {
    static ICON: std::cell::Cell<f32> = const { std::cell::Cell::new(STANDARD_ICON) };
}

/// The icon size in use now.
pub(crate) fn tile() -> f32 {
    ICON.with(|c| c.get())
}

/// Sets the icon size in use (the rail calls this when settings or its
/// width change).
pub(crate) fn set_tile(size: f32) {
    ICON.with(|c| c.set(size));
}

/// `icon_size` from settings: a whole step within range, else standard.
pub(crate) fn saved_icon_size() -> f32 {
    settings::get("rail", "icon_size").and_then(|v| v.as_f64()).map_or(STANDARD_ICON, |v| snap_icon(v as f32))
}

/// A size rounded to a step and kept in range.
pub(crate) fn snap_icon(size: f32) -> f32 {
    ((size / ICON_STEP).round() * ICON_STEP).clamp(MIN_ICON, MAX_ICON)
}

/// The narrow rail's thickness (the wide rail is EXPANDED): the icon and
/// room beside it for the running dot. 62 at the standard size. Rift's gap
/// on the rail's edge is this plus the space around it (`rail_gaps`).
pub(crate) fn rail() -> f32 {
    rail_for(tile())
}

pub(crate) fn rail_for(icon: f32) -> f32 {
    (icon * 1.55).round()
}

/// Space between icons, as in the Dock: 2 at the standard size.
pub(crate) fn gap() -> f32 {
    (tile() / 20.).round()
}

/// The wide rail's width: room for names beside the icons.
pub(crate) const EXPANDED: f32 = 240.;

/// Transparent room past the rail so its shadow isn't cut off.
pub(crate) const SHADOW_ROOM: f32 = 24.;

/// Popovers: widest size, and the gap between them and the rail.
pub(crate) const POPOVER: f32 = 300.;

/// Popovers sit just clear of the rail: overlapping translucent layers
/// would darken where they stack.
pub(crate) const POPOVER_GAP: f32 = 6.;

/// Tallest a popover gets; longer lists (a browser's tabs) scroll inside.
pub(crate) const POPOVER_MAX: f32 = 460.;


/// Which edge the rail is on (`side` in settings.json's rail block): right unless set
/// otherwise, a nod to LiteStep.
pub(crate) fn saved_side() -> items::Side {
    match settings::get("rail", "side").and_then(|v| v.as_str().map(String::from)).as_deref() {
        Some("left") => items::Side::Left,
        Some("bottom") => items::Side::Bottom,
        _ => items::Side::Right,
    }
}

/// Where along its edge the rail sits (`position`): the middle unless set.
pub(crate) fn saved_anchor() -> items::Anchor {
    match settings::get("rail", "position").and_then(|v| v.as_str().map(String::from)).as_deref() {
        Some("start") => items::Anchor::Start,
        Some("end") => items::Anchor::End,
        _ => items::Anchor::Center,
    }
}

/// The rail's length along its edge (`rail_length`); none fills the edge.
pub(crate) fn saved_length() -> Option<f32> {
    settings::get("rail", "length").and_then(|v| v.as_f64()).map(|v| v as f32)
}

/// The rail's items: `items` in its settings (default: Trash, then
/// Preferences), leaving out mods that are off or missing.
pub(crate) fn rail_items() -> Vec<String> {
    let schema = mods::manifest_settings("rail");
    let values = settings::values("rail", &schema);
    values
        .get("items")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|n| mods::exists(n) && mods::is_enabled(n))
        .collect()
}

/// Whether the rail hides until the pointer touches its edge (`autohide`).
pub(crate) fn saved_autohide() -> bool {
    settings::get("rail", "autohide").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Whether the rail is switched off (`hidden`).
pub(crate) fn saved_hidden() -> bool {
    settings::get("rail", "hidden").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// Space around the rail (`rail_margin`), 5 points unless set.
pub(crate) fn saved_margin() -> f32 {
    settings::get("rail", "margin").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(5.)
}

/// A section's saved size along the rail (`pinned_size`, `spaces_size`);
/// none fits its contents.
pub(crate) fn saved_size(key: &str) -> Option<f32> {
    settings::get("rail", key).and_then(|v| v.as_f64()).map(|v| v as f32)
}

/// Rift's outer gaps: room for the rail and the space around it, on its
/// edge; none when it's hidden.
pub(crate) fn rail_gaps(side: items::Side, labels: bool, margin: f32, hidden: bool) {
    if hidden {
        spaces::set_rail_gap(0, 0, 0);
        return;
    }
    let across = (rail_width(labels && side != items::Side::Bottom) + 2. * margin) as u32;
    match side {
        items::Side::Left => spaces::set_rail_gap(across, 0, 0),
        items::Side::Right => spaces::set_rail_gap(0, across, 0),
        items::Side::Bottom => spaces::set_rail_gap(0, 0, (rail() + 2. * margin) as u32),
    }
}

/// The rail's settings that decide where it sits in its window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    pub(crate) at_bottom: bool,
    /// On the right (when not on the bottom).
    pub(crate) right: bool,
    /// Names beside icons: the wide rail.
    pub(crate) labels: bool,
    pub(crate) margin: f32,
    pub(crate) position: items::Anchor,
    /// Along its edge; None fills the edge.
    pub(crate) length: Option<f32>,
    /// Taken off the length so overflowing apps end on a whole icon
    /// ([`whole_icons_trim`]); never saved.
    pub(crate) trim: f32,
}

/// How much to shorten the rail so its apps area, `room` long without any
/// trim, ends on a whole icon: only when its `rows` don't all fit (they
/// scroll), else none. Rows are `pitch` apart with `gap` between them.
pub(crate) fn whole_icons_trim(room: f32, rows: usize, pitch: f32, gap: f32) -> f32 {
    let content = rows as f32 * pitch - gap;
    if rows == 0 || content <= room + 0.5 {
        return 0.;
    }
    let over = (room + gap).rem_euclid(pitch);
    if over < 0.5 || pitch - over < 0.5 { 0. } else { over.round() }
}

/// The rail's rectangle in a window `ww` × `wh`: x, y, width, height.
/// `reveal` is how much of it shows (auto-hide): at 0 it's slid out past its
/// edge by its own thickness, its margin and room for its shadow.
pub(crate) fn rail_rect(p: &Placement, ww: f32, wh: f32, reveal: f32) -> (f32, f32, f32, f32) {
    let m = p.margin;
    let thick = if p.at_bottom { rail() } else { rail_width(p.labels) };
    let avail = if p.at_bottom { ww - 2. * m } else { wh - 2. * m };
    let len = p.length.map_or(avail, |l| l.clamp(MIN_LENGTH.min(avail), avail.max(0.)));
    let len = (len - p.trim).max(MIN_LENGTH.min(len));
    let start = m + match p.position {
        items::Anchor::Start => 0.,
        items::Anchor::Center => (avail - len) / 2.,
        items::Anchor::End => avail - len,
    };
    let away = (1. - reveal) * (thick + m + SHADOW_ROOM);
    if p.at_bottom {
        (start, wh - thick - m + away, len, thick)
    } else if p.right {
        (ww - thick - m + away, start, thick, len)
    } else {
        (m - away, start, thick, len)
    }
}

/// The shortest the rail can be dragged.
pub(crate) const MIN_LENGTH: f32 = 160.;

/// The rail window on a side: the widest rail, a popover beside it, room
/// for shadows and the most space around it.
pub(crate) const SIDE_WINDOW: f32 = EXPANDED + POPOVER_GAP + POPOVER + SHADOW_ROOM + 16.;

/// The rail window on the bottom: the rail, a popover above it, and room.
/// Room for the bottom rail at its largest icon size.
pub(crate) const BOTTOM_WINDOW: f32 = 100. + POPOVER_GAP + POPOVER_MAX + SHADOW_ROOM + 16.;

/// How wide the rail is: labels on, else wide or narrow.
pub(crate) fn rail_width(expanded: bool) -> f32 {
    if expanded { EXPANDED } else { rail() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(right: bool) -> Placement {
        Placement { at_bottom: false, right, labels: false, margin: 5., position: items::Anchor::Center, length: None, trim: 0. }
    }

    #[test]
    fn the_rail_fills_its_edge_inside_its_margin() {
        // Right edge of a 400 × 900 window: 5 pt in from the edge, top and bottom.
        assert_eq!(rail_rect(&side(true), 400., 900., 1.), (400. - rail() - 5., 5., rail(), 890.));
        assert_eq!(rail_rect(&side(false), 400., 900., 1.), (5., 5., rail(), 890.));
        let bottom = Placement { at_bottom: true, ..side(true) };
        assert_eq!(rail_rect(&bottom, 1000., 600., 1.), (5., 600. - rail() - 5., 990., rail()));
    }

    #[test]
    fn a_shorter_rail_sits_where_its_position_says() {
        let at = |position| rail_rect(&Placement { length: Some(300.), position, ..side(true) }, 400., 900., 1.).1;
        assert_eq!(at(items::Anchor::Start), 5.);
        assert_eq!(at(items::Anchor::Center), 5. + (890. - 300.) / 2.);
        assert_eq!(at(items::Anchor::End), 5. + 890. - 300.);
    }

    #[test]
    fn lengths_are_held_between_the_shortest_and_the_edge() {
        let len = |l| rail_rect(&Placement { length: Some(l), ..side(true) }, 400., 900., 1.).3;
        assert_eq!(len(10.), MIN_LENGTH);
        assert_eq!(len(5000.), 890.);
        // A window too small for the shortest: the edge wins.
        assert_eq!(rail_rect(&Placement { length: Some(10.), ..side(true) }, 400., 100., 1.).3, 90.);
    }

    #[test]
    fn hidden_it_slides_out_past_its_own_edge() {
        let (x, ..) = rail_rect(&side(true), 400., 900., 0.);
        assert!(x >= 400., "right rail hidden at x {x}");
        let (x, _, w, _) = rail_rect(&side(false), 400., 900., 0.);
        assert!(x + w <= 0., "left rail hidden ends at {}", x + w);
        let (_, y, ..) = rail_rect(&Placement { at_bottom: true, ..side(true) }, 1000., 600., 0.);
        assert!(y >= 600., "bottom rail hidden at y {y}");
        // Wide on a side: thicker.
        assert_eq!(rail_rect(&Placement { labels: true, ..side(true) }, 400., 900., 1.).2, EXPANDED);
    }

    #[test]
    fn rift_keeps_room_for_the_rail_and_its_margin() {
        assert_eq!((rail_width(false) + 2. * 5.) as u32, 72);
        assert_eq!((rail_width(true) + 2. * 5.) as u32, (EXPANDED + 10.) as u32);
    }

    #[test]
    fn overflowing_apps_end_on_a_whole_icon() {
        // 42 apart, 2 between: 5 rows take 208.
        assert_eq!(whole_icons_trim(300., 5, 42., 2.), 0.);
        // 20 rows in 300: 7 whole rows take 292, so 8 comes off.
        assert_eq!(whole_icons_trim(300., 20, 42., 2.), 8.);
        // Already whole: nothing.
        assert_eq!(whole_icons_trim(292., 20, 42., 2.), 0.);
        assert_eq!(whole_icons_trim(300., 0, 42., 2.), 0.);
    }
}
