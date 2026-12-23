//! Managr's colors, light and dark, following the system appearance: the
//! semantic roles of the theme in use (theme.rs). Managr's own theme
//! (app/theme/managr.json) takes light from Claude's light sidebar: warm
//! stone grays, a white content area, near-black text. Dark keeps the same
//! warmth at the lightness you chose for the rail (85% black) and column
//! (75% black).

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
    /// The open column's fill (and the open row's tab).
    column = "column",
    fg = "fg",
    /// Secondary text: counts, subtitles, headings.
    muted = "muted",
    /// Faintest text: shortcuts, section dividers.
    dim = "dim",
    /// Lines between rail and column, and around tiles.
    border = "border",
    /// A see-through wash behind the current item's icon.
    tile = "tile",
    /// What wants you: signal badges, today's date.
    alert = "alert",
    /// A badge that isn't urgent: dark enough for white text.
    quiet = "quiet",
    on_alert = "onAlert",
    /// A card's fill.
    surface = "surface",
    /// A fill a step up from its surface.
    raised = "raised",
    hover = "hover",
    selected = "selected",
    /// A field's border.
    input = "input",
    accent = "accent",
    on_accent = "onAccent",
    /// A primary button's fill, and its text.
    solid = "solid",
    on_solid = "onSolid",
    /// Selected text.
    selection = "selection",
    /// Agents' and tasks' states.
    working = "working",
    blocked = "blocked",
    done = "done",
    idle = "idle",
}

impl Palette {
    /// A hover or tile wash: white on dark, black on light.
    pub fn wash(&self, amount: f32) -> Hsla {
        if self.dark { gpui::hsla(0., 0., 1., amount) } else { gpui::hsla(0., 0., 0., amount * 0.9) }
    }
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
