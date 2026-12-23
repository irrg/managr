//! Shared building blocks for Managr's own windows (tiles, surfaces): the
//! palette following light and dark, and the theme following its setting
//! and file.

use gpui::App;

use crate::palette;

/// The palette follows the window's light or dark appearance.
pub(crate) fn follow_appearance(window: &gpui::Window) {
    use gpui::WindowAppearance::*;
    palette::set_dark(matches!(window.appearance(), Dark | VibrantDark));
}

/// Set (again) when the theme in use changes: windows observe it and draw
/// their mods again (`cx.observe_global::<ThemeChanged>`).
pub(crate) struct ThemeChanged;

impl gpui::Global for ThemeChanged {}

/// Looks at the theme setting and file each second, in this process
/// (Managr, or a tile), and redraws everything when the theme changes.
/// The first look also writes or clears the theme's `.error`.
pub(crate) fn watch_theme(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            if crate::theme::poll() {
                cx.update(|cx| {
                    crate::mods::apply_theme(cx);
                    crate::embed::refresh_all(cx);
                    cx.set_global(ThemeChanged);
                    cx.refresh_windows();
                });
            }
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
        }
    })
    .detach();
}
