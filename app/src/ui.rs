//! Shared building blocks for Managr's own windows (tiles, surfaces): the
//! palette following light and dark, and the colors mods' theme() hands
//! out.

use gpui::Hsla;

use crate::{p, palette};

/// An icon-shaped tile behind the current item (mods' `theme().tile`).
pub(crate) fn tile_current() -> Hsla {
    p().wash(0.18)
}

/// What wants you: signal badges, and mods' `theme().alert`.
pub(crate) const ALERT: u32 = 0xe5484d;
/// A signal badge that isn't urgent: dark enough for white text.
pub(crate) const QUIET_BADGE: u32 = 0x636366;
/// The palette follows the window's light or dark appearance.
pub(crate) fn follow_appearance(window: &gpui::Window) {
    use gpui::WindowAppearance::*;
    palette::set_dark(matches!(window.appearance(), Dark | VibrantDark));
}
