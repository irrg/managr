//! Assets compiled into sidestep: Lucide's icons (assets/icons, ISC license in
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
        Ok(Embedded::get(path).map(|f| f.data))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Embedded::iter().filter(|p| p.starts_with(path)).map(|p| SharedString::from(p.to_string())).collect())
    }
}

/// Whether Lucide has an icon by this name.
pub fn has_icon(name: &str) -> bool {
    Embedded::get(&format!("icons/{name}.svg")).is_some()
}

/// A Lucide icon by name ("house", "book-open").
pub fn icon(name: &str) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg")))
}
