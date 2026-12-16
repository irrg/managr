//! Apps pinned to all spaces, Dock-style: shown in every space whether or
//! not they're running. Pinning and "on all spaces" are separate: an app
//! pinned to one space is in that space's `apps` (its windows open there
//! too), and an unpinned app on all spaces is in `all_spaces`, shown
//! everywhere while it runs. Kept in settings.json as the `windows` mod's `pinned`
//! (bundle ids, in order); pinned.toml before mod spec 0.2, moved over once.
//! Seeded from the Dock's own kept apps the first time, then Managr's
//! alone (changing it never touches the Dock).

use objc2::msg_send;
use objc2::runtime::AnyObject;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub bundle: String,
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    app: Vec<App>,
}

fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/managr/pinned.toml")
}

/// The pinned apps; the first time (Managr calls it at launch), moved
/// over from pinned.toml (renamed pinned.toml.moved) or seeded from the
/// Dock. The apps mod keeps them from then on.
pub fn load() -> Vec<App> {
    if let Some(serde_json::Value::Array(list)) = crate::settings::get("windows", "pinned") {
        return list.iter().filter_map(|b| b.as_str()).map(app).collect();
    }
    let list = match std::fs::read_to_string(path()) {
        Ok(text) => parse(&text),
        Err(_) => from_dock(),
    };
    // The old file goes only once its apps are safely saved.
    if store(&list).is_ok() && path().exists() {
        let _ = std::fs::rename(path(), path().with_extension("toml.moved"));
    }
    list
}

/// An app by bundle id, named after where it's installed.
pub fn app(bundle: &str) -> App {
    let name = crate::pin::app_path(bundle)
        .and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| bundle.to_string());
    App { name, bundle: bundle.to_string() }
}

fn store(list: &[App]) -> Result<(), String> {
    let bundles: Vec<serde_json::Value> = list.iter().map(|a| serde_json::Value::from(a.bundle.clone())).collect();
    crate::settings::try_set("windows", "pinned", serde_json::Value::Array(bundles))
}

fn parse(text: &str) -> Vec<App> {
    toml::from_str::<File>(text).map(|f| f.app).unwrap_or_else(|e| {
        eprintln!("managr: pinned.toml: {e}");
        Vec::new()
    })
}


/// The Dock's kept apps (its `persistent-apps`), in order.
fn from_dock() -> Vec<App> {
    let mut out = Vec::new();
    unsafe {
        let defaults: *mut AnyObject = msg_send![objc2::class!(NSUserDefaults), standardUserDefaults];
        let domain = objc2_foundation::NSString::from_str("com.apple.dock");
        let dock: *mut AnyObject = msg_send![defaults, persistentDomainForName: &*domain];
        if dock.is_null() {
            return out;
        }
        let key = |k: &str| objc2_foundation::NSString::from_str(k);
        let apps: *mut AnyObject = msg_send![dock, objectForKey: &*key("persistent-apps")];
        if apps.is_null() {
            return out;
        }
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let entry: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let tile: *mut AnyObject = msg_send![entry, objectForKey: &*key("tile-data")];
            if tile.is_null() {
                continue;
            }
            let text = |k: &str| -> Option<String> {
                let v: *mut AnyObject = msg_send![tile, objectForKey: &*key(k)];
                let is_string: bool = !v.is_null() && msg_send![v, isKindOfClass: objc2::class!(NSString)];
                if !is_string {
                    return None;
                }
                let utf8: *const std::ffi::c_char = msg_send![v, UTF8String];
                (!utf8.is_null()).then(|| std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())
            };
            if let (Some(name), Some(bundle)) = (text("file-label"), text("bundle-identifier")) {
                out.push(App { name, bundle });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, bundle: &str) -> App {
        App { name: name.into(), bundle: bundle.into() }
    }

    #[test]
    fn old_pinned_toml_reads_in_order() {
        // The file pinned apps lived in before settings.json, moved over once.
        let text = "# Apps kept in managr's rail\n\n[[app]]\nname = \"Music\"\nbundle = \"com.apple.Music\"\n\n[[app]]\nname = \"Dia\"\nbundle = \"company.thebrowser.dia\"\n";
        assert_eq!(parse(text), vec![app("Music", "com.apple.Music"), app("Dia", "company.thebrowser.dia")]);
    }

    #[test]
    fn broken_or_empty_files_mean_nothing_pinned() {
        assert!(parse("").is_empty());
        assert!(parse("app = 3").is_empty());
    }
}

