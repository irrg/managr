//! How the bars look, from `~/.config/sidestep/look.toml` (created with the
//! defaults on first run). Each bar has its own blur and tint:
//!
//! ```toml
//! [rail]
//! blur = 0.6   # 0 = sharp, 1 = fully blurred
//! tint = 0.45  # how much color over the blur: 0 = none, 1 = solid
//!              # (the colors follow light or dark mode)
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
}

impl Default for Bar {
    fn default() -> Self {
        Bar { blur: 0.0, tint: 1.0 }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
pub struct Look {
    pub rail: Bar,
    pub column: Bar,
}

const DEFAULT: &str = "# How sidestep's bars look. Changes apply on relaunch.\n\
# blur: 0 = sharp, 1 = fully blurred. tint: color over it, 0 = none, 1 = solid.\n# The colors themselves follow light or dark mode.\n\n\
[rail]\nblur = 0.0\ntint = 1.0\n\n[column]\nblur = 0.0\ntint = 1.0\n";

fn parse(text: &str) -> Result<Look, toml::de::Error> {
    toml::from_str(text)
}

pub fn load() -> Look {
    let path = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/look.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).unwrap_or_else(|e| {
            eprintln!("sidestep: {}: {e}", path.display());
            Look::default()
        }),
        Err(_) => {
            let _ = std::fs::write(&path, DEFAULT);
            Look::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_parses_to_defaults() {
        let l = parse(DEFAULT).unwrap();
        let d = Bar::default();
        assert_eq!((l.rail.blur, l.rail.tint), (d.blur, d.tint));
        assert_eq!((l.column.blur, l.column.tint), (d.blur, d.tint));
    }

    #[test]
    fn missing_values_use_defaults() {
        let l = parse("[column]\ntint = 0.5\n").unwrap();
        assert_eq!(l.column.tint, 0.5);
        assert_eq!(l.column.blur, Bar::default().blur);
        assert_eq!(l.rail.tint, Bar::default().tint);
    }

    #[test]
    fn bad_values_are_errors() {
        assert!(parse("[rail]\nblur = \"lots\"\n").is_err());
    }
}
