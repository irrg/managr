//! Sidestep's colors, light and dark, following the system appearance.
//!
//! Light is taken from Claude's light sidebar: warm stone grays, a white
//! content area, near-black text. Dark keeps the same warmth at the
//! lightness you chose for the rail (85% black) and column (75% black).

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{Hsla, rgb};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// The rail's fill.
    pub rail: Hsla,
    /// The open column's fill (and the open row's tab).
    pub column: Hsla,
    pub fg: Hsla,
    /// Secondary text: counts, subtitles, headings.
    pub muted: Hsla,
    /// Faintest text: shortcuts, section dividers.
    pub dim: Hsla,
    /// Lines between rail and column, and around tiles.
    pub border: Hsla,
}

impl Palette {
    /// A hover or tile wash: white on dark, black on light.
    pub fn wash(&self, amount: f32) -> Hsla {
        if self.dark { gpui::hsla(0., 0., 1., amount) } else { gpui::hsla(0., 0., 0., amount * 0.9) }
    }
}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

pub fn light() -> Palette {
    Palette {
        dark: false,
        rail: hex(0xedebe9),
        column: hex(0xffffff),
        fg: hex(0x111111),
        muted: hex(0x5a5854),
        dim: hex(0x8a8682),
        border: hex(0xd4d4d2),
    }
}

pub fn dark() -> Palette {
    Palette {
        dark: true,
        rail: hex(0x272524),
        column: hex(0x403e3b),
        fg: hex(0xece9e4),
        muted: hex(0xbbb7af),
        dim: hex(0x7a7670),
        border: hex(0x4a4743),
    }
}

static DARK: AtomicBool = AtomicBool::new(true);

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// The lightest glass tint text is drawn on, in thousandths; above 1000,
/// solid.
static GLASS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1001);

/// Says how clear the glass under text is (None: solid). Secondary text
/// grows stronger as the tint thins, since less of the palette's own color
/// lies between it and whatever is behind the glass.
pub fn set_glass_tint(tint: Option<f32>) {
    let v = tint.map_or(1001, |t| (t.clamp(0., 1.) * 1000.) as u32);
    GLASS.store(v, Ordering::Relaxed);
}

/// Text colors for glass `tint` thick: at the tint they were chosen for
/// (0.65) and up, as they are; thinner, muted and dim move toward fg.
pub fn on_glass(mut p: Palette, tint: f32) -> Palette {
    let k = (tint / 0.65).clamp(0., 1.);
    p.muted = mix(p.fg, p.muted, 0.5 + 0.5 * k);
    p.dim = mix(p.fg, p.dim, 0.4 + 0.6 * k);
    p
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (gpui::Rgba::from(a), gpui::Rgba::from(b));
    gpui::Rgba { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }.into()
}

/// The palette for the current appearance, its secondary text fitted to
/// the glass it's drawn on.
pub fn p() -> Palette {
    let base = if DARK.load(Ordering::Relaxed) { dark() } else { light() };
    match GLASS.load(Ordering::Relaxed) {
        v if v <= 1000 => on_glass(base, v as f32 / 1000.),
        _ => base,
    }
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
    fn thinner_glass_means_stronger_text() {
        for base in [light(), dark()] {
            let thin = on_glass(base, 0.2);
            assert!(contrast(thin.muted, base.fg) < contrast(base.muted, base.fg));
            assert!(contrast(thin.dim, base.fg) < contrast(base.dim, base.fg));
            let same = on_glass(base, 0.65);
            assert!(contrast(same.muted, base.muted) < 1.01);
        }
    }

    #[test]
    fn column_is_lighter_than_rail() {
        for p in [light(), dark()] {
            assert!(p.column.l > p.rail.l);
        }
    }
}
