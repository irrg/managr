//! Managr's colors, light and dark, following the system appearance: the
//! semantic roles of the theme in use (theme.rs). Managr's own theme
//! (app/theme/managr.json, from the design of 2026-12-23): warm greys and
//! a blue accent, the rail a step darker than cards in both.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::Hsla;

/// The palette and theme()'s roles, from one list: each field and the
/// role it is (theme.rs, decision 0036).
macro_rules! palette {
    ($($(#[$doc:meta])* $field:ident = $role:literal,)*) => {
        /// One appearance's colours, from the theme in use.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette {
            pub dark: bool,
            $($(#[$doc])* pub $field: Hsla,)*
        }

        impl Palette {
            /// A palette with each role's colour from `role`.
            pub fn from_roles(dark: bool, mut role: impl FnMut(&str) -> Hsla) -> Palette {
                Palette { dark, $($field: role($role),)* }
            }

            /// A role's colour, by its name in a theme.
            pub fn role(&self, name: &str) -> Option<Hsla> {
                match name {
                    $($role => Some(self.$field),)*
                    _ => None,
                }
            }
        }

        /// Every semantic role, in the order theme() gives them.
        pub const ROLES: &[&str] = &[$($role),*];
    };
}

palette! {
    /// The rail's fill.
    rail = "rail",
    /// Same as `surface`: kept for the code that reads it.
    column = "column",
    /// Main text.
    fg = "fg",
    /// Secondary text: counts, subtitles, notes.
    muted = "muted",
    /// Faintest text: hints, placeholders, a running app's dot.
    dim = "dim",
    /// Lines between rows, around cards and the rail.
    border = "border",
    /// The wash behind the rail's current item (same as `selected`).
    tile = "tile",
    /// A badge for what wants you. Never errors (`danger`).
    alert = "alert",
    /// A badge that has news: dark enough for `onAlert` text.
    quiet = "quiet",
    on_alert = "onAlert",
    /// Cards, menus and windows.
    surface = "surface",
    /// The solid box that holds rows.
    raised = "raised",
    /// A see-through wash under the pointer.
    hover = "hover",
    /// A see-through wash behind the current or pressed row.
    selected = "selected",
    /// A field's outline, a switch's track when off, a close button.
    input = "input",
    /// The primary button, a switch that's on.
    accent = "accent",
    on_accent = "onAccent",
    /// A window's close button under the pointer, and its `x`.
    solid = "solid",
    on_solid = "onSolid",
    /// Selected text.
    selection = "selection",
    /// Agents' and tasks' states: text and icons, never fills.
    working = "working",
    blocked = "blocked",
    done = "done",
    idle = "idle",
    /// Inside of a text field.
    field = "field",
    /// Text and icons of something that can't be used.
    disabled = "disabled",
    /// The keyboard focus ring.
    focus = "focus",
    /// A quiet button's fill, at rest and hovered.
    control = "control",
    control_hover = "controlHover",
    /// A primary button's fill, hovered.
    accent_hover = "accentHover",
    /// Error and destructive text and icons; warnings.
    danger = "danger",
    warning = "warning",
    /// Chart marks: the first series and the second.
    chart_a = "chartA",
    chart_b = "chartB",
    /// Icon tile fills, and the glyph on them.
    icon_blue = "iconBlue",
    icon_green = "iconGreen",
    icon_orange = "iconOrange",
    icon_purple = "iconPurple",
    icon_teal = "iconTeal",
    icon_gray = "iconGray",
    on_icon = "onIcon",
}

/// Managr's own theme's light palette.
#[cfg(test)]
pub fn light() -> Palette {
    crate::theme::default_theme().light
}

/// Managr's own theme's dark palette.
#[cfg(test)]
pub fn dark() -> Palette {
    crate::theme::default_theme().dark
}

static DARK: AtomicBool = AtomicBool::new(true);

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// The palette for the current appearance, from the theme in use.
pub fn p() -> Palette {
    crate::theme::current().palette(DARK.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    // WCAG relative luminance contrast.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        fn lum(c: Hsla) -> f32 {
            let c = gpui::Rgba::from(c);
            let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_is_readable_on_both_bars() {
        for p in [light(), dark()] {
            for bg in [p.rail, p.column] {
                assert!(contrast(p.fg, bg) >= 7., "fg");
                // Counts like "37 tabs" must stay legible (WCAG AA).
                assert!(contrast(p.muted, bg) >= 4.5, "muted {}", contrast(p.muted, bg));
                assert!(contrast(p.dim, bg) >= 2., "dim");
            }
        }
    }

    #[test]
    fn column_is_lighter_than_rail() {
        for p in [light(), dark()] {
            assert!(p.column.l > p.rail.l);
        }
    }
}
