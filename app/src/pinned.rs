//! Apps pinned to all spaces, Dock-style: shown in every space whether or
//! not they're running. Kept in settings.json as the `windows` mod's `pinned`
//! (bundle ids, in order); pinned.toml before mod spec 0.2, moved over once.
//! Seeded from the Dock's own kept apps the first time, then Sidestep's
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

const HEADER: &str = "# Apps kept in sidestep's rail, in order, shown in every space.\n\
# Seeded from your Dock on first run; edit freely (or right-click an app: Pin to All Spaces).\n\n";

fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/pinned.toml")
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
    save(&list);
    if path().exists() {
        let _ = std::fs::rename(path(), path().with_extension("toml.moved"));
    }
    list
}

/// An app by bundle id, named after where it's installed.
fn app(bundle: &str) -> App {
    let name = crate::pin::app_path(bundle)
        .and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| bundle.to_string());
    App { name, bundle: bundle.to_string() }
}

pub fn save(list: &[App]) {
    let bundles: Vec<serde_json::Value> = list.iter().map(|a| serde_json::Value::from(a.bundle.clone())).collect();
    crate::settings::set("windows", "pinned", serde_json::Value::Array(bundles));
}

fn parse(text: &str) -> Vec<App> {
    toml::from_str::<File>(text).map(|f| f.app).unwrap_or_else(|e| {
        eprintln!("sidestep: pinned.toml: {e}");
        Vec::new()
    })
}

fn render(list: &[App]) -> String {
    let body = toml::to_string(&File { app: list.to_vec() }).unwrap_or_default();
    format!("{HEADER}{body}")
}

/// Adds an app at the end, unless it's already there.
pub fn with(list: &[App], app: App) -> Vec<App> {
    let mut out = list.to_vec();
    if !out.iter().any(|a| a.bundle == app.bundle) {
        out.push(app);
    }
    out
}

/// Puts an app at `index` (counted in the list as it is), moving it there if
/// it's already pinned, adding it if not.
pub fn placed(list: &[App], app: App, index: usize) -> Vec<App> {
    let from = list.iter().position(|a| a.bundle == app.bundle);
    let mut out = without(list, &app.bundle);
    // Taking it out first shifts later places up by one.
    let index = match from {
        Some(from) if from < index => index - 1,
        _ => index,
    };
    out.insert(index.min(out.len()), app);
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
    fn round_trips_in_order() {
        let list = vec![app("Music", "com.apple.Music"), app("Dia", "company.thebrowser.dia")];
        let text = render(&list);
        assert!(text.starts_with("# Apps kept"));
        assert_eq!(parse(&text), list);
    }

    #[test]
    fn broken_or_empty_files_mean_nothing_pinned() {
        assert!(parse("").is_empty());
        assert!(parse("app = 3").is_empty());
    }

    #[test]
    fn placing_moves_or_adds() {
        let list = vec![app("A", "a"), app("B", "b"), app("C", "c")];
        let order = |l: Vec<App>| l.into_iter().map(|a| a.name).collect::<Vec<_>>().join("");
        // Dropped on C's place (before C): A moves between B and C.
        assert_eq!(order(placed(&list, app("A", "a"), 2)), "BAC");
        // Dropped at the end.
        assert_eq!(order(placed(&list, app("A", "a"), 3)), "BCA");
        // Moved up to the top.
        assert_eq!(order(placed(&list, app("C", "c"), 0)), "CAB");
        // Onto its own place: nothing changes.
        assert_eq!(order(placed(&list, app("B", "b"), 1)), "ABC");
        // Not pinned yet: added there.
        assert_eq!(order(placed(&list, app("D", "d"), 1)), "ADBC");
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
