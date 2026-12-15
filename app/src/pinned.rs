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

/// The pinned apps; the first time, moved over from pinned.toml (renamed
/// pinned.toml.moved) or seeded from the Dock.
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

pub fn save(list: &[App]) {
    if let Err(e) = store(list) {
        eprintln!("managr: cannot save pinned apps in settings.json: {e}");
    }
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


/// Adds an app at the end, unless it's already there.
pub fn with(list: &[App], app: App) -> Vec<App> {
    let mut out = list.to_vec();
    if !out.iter().any(|a| a.bundle == app.bundle) {
        out.push(app);
    }
    out
}


/// Puts an app at `index` in the list as it reads without that app (what
/// the rail shows while the app is being dragged).
pub fn inserted(list: &[App], app: App, index: usize) -> Vec<App> {
    let mut out = without(list, &app.bundle);
    out.insert(index.min(out.len()), app);
    out
}

pub fn without(list: &[App], bundle: &str) -> Vec<App> {
    list.iter().filter(|a| a.bundle != bundle).cloned().collect()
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

    #[test]
    fn inserting_counts_without_the_dragged_app() {
        let list = vec![app("A", "a"), app("B", "b"), app("C", "c")];
        let order = |l: Vec<App>| l.into_iter().map(|a| a.name).collect::<Vec<_>>().join("");
        // A dragged: the rail shows B C; the gap between them is 1.
        assert_eq!(order(inserted(&list, app("A", "a"), 1)), "BAC");
        assert_eq!(order(inserted(&list, app("A", "a"), 2)), "BCA");
        assert_eq!(order(inserted(&list, app("C", "c"), 0)), "CAB");
        assert_eq!(order(inserted(&list, app("D", "d"), 3)), "ABCD");
    }

    #[test]
    fn pin_and_unpin() {
        let list = vec![app("Music", "com.apple.Music")];
        let more = with(&list, app("Dia", "company.thebrowser.dia"));
        assert_eq!(more.len(), 2);
        assert_eq!(with(&more, app("Music again", "com.apple.Music")).len(), 2);
        assert_eq!(without(&more, "com.apple.Music"), vec![app("Dia", "company.thebrowser.dia")]);
    }
}

/// Unpinned apps shown on every space while they run (`windows.all_spaces`).
pub fn load_all_spaces() -> Vec<String> {
    match crate::settings::get("windows", "all_spaces") {
        Some(serde_json::Value::Array(list)) => list.iter().filter_map(|b| b.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

pub fn save_all_spaces(list: &[String]) {
    let value = if list.is_empty() { serde_json::Value::Null } else { serde_json::Value::from(list.to_vec()) };
    crate::settings::set("windows", "all_spaces", value);
}
