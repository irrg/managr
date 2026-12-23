//! Managr's colors for mods.

use super::*;

/// Gives herdr's base components Managr's colors. Call again when the
/// appearance changes.
pub fn apply_theme(cx: &mut App) {
    let p = palette::p();
    let tokens = serde_json::json!({
        "background": hex(p.rail), "foreground": hex(p.fg),
        "surface": hex(p.surface), "surface_foreground": hex(p.fg),
        "primary": hex(p.fg), "primary_foreground": hex(p.rail),
        "secondary": hex(p.wash(0.08)), "secondary_foreground": hex(p.fg),
        "muted": hex(p.wash(0.08)), "muted_foreground": hex(p.muted),
        "accent": hex(p.wash(0.12)), "accent_foreground": hex(p.fg),
        "destructive": crate::theme::css(p.alert), "destructive_foreground": crate::theme::css(p.on_alert),
        "border": hex(p.border), "input": hex(p.input), "ring": hex(p.muted),
        "selection": hex(p.wash(0.2)),
    });
    match serde_json::from_value::<gpui_base::ColorTokens>(tokens) {
        Ok(colors) => {
            let theme = gpui_base::Theme::global_mut(cx);
            theme.appearance = if p.dark { gpui_base::ThemeAppearance::Dark } else { gpui_base::ThemeAppearance::Light };
            theme.tokens.colors = colors;
        }
        Err(e) => eprintln!("managr: cannot apply the theme to mods: {e}"),
    }
}

pub fn hex(c: Hsla) -> String {
    let c = Rgba::from(c);
    let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b), b(c.a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_rgba() {
        assert_eq!(hex(gpui::rgb(0x272524).into()), "#272524ff");
    }
}
