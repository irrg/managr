//! Assets compiled into managr: Lucide's icons (assets/icons, ISC license in
//! assets/icons/LICENSE-lucide). Drawn with `icon("house")`, tinted by the
//! text color.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString, Svg, svg};

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
struct Embedded;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(png) = crate::capture::asset(path).or_else(|| crate::icons::asset(path)) {
            return Ok(Some(Cow::Owned(png)));
        }
        if let Some(f) = Embedded::get(path) {
            return Ok(Some(f.data));
        }
        // herdr mods name their files from herdr-app's home ("mods/asks/x.svg",
        // "icons/claude.svg").
        if path.starts_with("mods/") || path.starts_with("icons/") {
            if !path.split('/').any(|p| p == "..") {
                if let Ok(bytes) = std::fs::read(crate::herdr_compat::home().join(path)) {
                    return Ok(Some(Cow::Owned(bytes)));
                }
            }
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Embedded::iter().filter(|p| p.starts_with(path)).map(|p| SharedString::from(p.to_string())).collect())
    }
}

/// Whether Lucide has an icon by this name.
pub fn has_icon(name: &str) -> bool {
    Embedded::get(&format!("icons/{name}.svg")).is_some()
}

/// A Lucide icon's SVG text, by name.
pub fn icon_svg(name: &str) -> Option<String> {
    Embedded::get(&format!("icons/{name}.svg")).map(|f| String::from_utf8_lossy(&f.data).into_owned())
}

/// A Lucide icon by name ("house", "book-open").
pub fn icon(name: &str) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg")))
}
