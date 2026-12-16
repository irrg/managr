//! Shared building blocks for Managr's own windows (Preferences, tiles,
//! surfaces): a switch, the palette following light and dark, and the
//! colors mods' theme() hands out.

use gpui::prelude::*;
use gpui::{Hsla, div, px, rgb};

use crate::{p, palette};

/// An icon-shaped tile behind the current item (mods' `theme().tile`).
pub(crate) fn tile_current() -> Hsla {
    p().wash(0.18)
}

/// What wants you: signal badges, and mods' `theme().alert`.
pub(crate) const ALERT: u32 = 0xe5484d;
/// A signal badge that isn't urgent: dark enough for white text.
pub(crate) const QUIET_BADGE: u32 = 0x636366;
/// A switch that's on.
const ON: u32 = 0x64d2ff;

/// A small on/off switch.
pub(crate) fn switch(on: bool) -> impl IntoElement {
    div()
        .w(px(28.))
        .h(px(16.))
        .p(px(2.))
        .rounded_full()
        .flex()
        .when(on, |el| el.justify_end())
        .bg(if on { rgb(ON).into() } else { p().wash(0.18) })
        .child(div().size(px(12.)).rounded_full().bg(rgb(0xffffff)))
}

/// The palette follows the window's light or dark appearance.
pub(crate) fn follow_appearance(window: &gpui::Window) {
    use gpui::WindowAppearance::*;
    palette::set_dark(matches!(window.appearance(), Dark | VibrantDark));
}
