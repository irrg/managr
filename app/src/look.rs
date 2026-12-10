//! How the bars look, from `~/.config/marmot/look.toml` (created with the
//! defaults on first run). Each bar has its own blur and tint:
//!
//! ```toml
//! [rail]
//! blur = 0.6   # 0 = sharp, 1 = fully blurred
//! tint = 0.45  # how much color over the blur: 0 = none, 1 = solid
//! shade = 0.06 # the color's lightness: 0 = black, 1 = white
//!
//! [column]
//! blur = 0.6
//! tint = 0.45
//! ```

use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub blur: f32,
    pub tint: f32,
    /// The tint's lightness: 0 = black, 1 = white.
    pub shade: f32,
}

impl Default for Bar {
    fn default() -> Self {
        Bar { blur: 0.0, tint: 1.0, shade: 0.12 }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Look {
    pub rail: Bar,
    pub column: Bar,
}

const DEFAULT: &str = "# How marmot's bars look. Changes apply on relaunch.\n\
# blur: 0 = sharp, 1 = fully blurred. tint: color over it, 0 = none, 1 = solid.\n# shade: that color's lightness, 0 = black, 1 = white.\n\n\
[rail]\nblur = 0.0\ntint = 1.0\nshade = 0.12\n\n[column]\nblur = 0.0\ntint = 1.0\nshade = 0.12\n";

pub fn load() -> Look {
    let path = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/marmot/look.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
            eprintln!("marmot: {}: {e}", path.display());
            Look::default()
        }),
        Err(_) => {
            let _ = std::fs::write(&path, DEFAULT);
            Look::default()
        }
    }
}
