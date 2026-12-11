//! Apps kept in the rail, Dock-style: shown in every space whether or not
//! they're running. Kept in `~/.config/sidestep/pinned.toml`, seeded from the
//! Dock's own kept apps the first time, then Sidestep's alone (changing it
//! never touches the Dock).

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
# Seeded from your Dock on first run; edit freely (or right-click in the rail).\n\n";

fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep/pinned.toml")
}

/// The pinned apps, creating the file from the Dock the first time.
pub fn load() -> Vec<App> {
    match std::fs::read_to_string(path()) {
        Ok(text) => parse(&text),
        Err(_) => {
            let list = from_dock();
            save(&list);
            list
        }
    }
}

pub fn save(list: &[App]) {
    let _ = std::fs::write(path(), render(list));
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
    fn pin_and_unpin() {
        let list = vec![app("Music", "com.apple.Music")];
        let more = with(&list, app("Dia", "company.thebrowser.dia"));
        assert_eq!(more.len(), 2);
        assert_eq!(with(&more, app("Music again", "com.apple.Music")).len(), 2);
        assert_eq!(without(&more, "com.apple.Music"), vec![app("Dia", "company.thebrowser.dia")]);
    }
}
