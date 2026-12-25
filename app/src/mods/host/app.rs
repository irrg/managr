//! Managr itself: window controls, Preferences, tiles, quitting, the theme.

use super::*;

pub(super) fn register(m: HostModule, name: String) -> HostModule {
    m
        // Window controls, for title bar mods. Closing waits for the current
        // event to finish: the window can't go away under its own handler.
        .function("closeWindow", |_| {
            herdr_shell::with_current(|window, cx| {
                crate::surface::forget_window(window.window_handle().window_id().as_u64());
                window.defer(cx, |window, _| window.remove_window())
            });
            Ok(HostValue::Null)
        })
        .function("openPreferences", |a| {
            let page = a.string(0).ok().filter(|p| crate::prefs::PAGES.contains(p)).map(String::from);
            request(Request::Preferences(page));
            Ok(HostValue::Null)
        })
        // The mods that open as tiles (on), and opening one.
        .function("tiles", |_| {
            let list: Vec<serde_json::Value> = launchable()
                .into_iter()
                .filter(|(n, _)| is_enabled(n))
                .map(|(name, title)| serde_json::json!({ "name": name, "title": title, "popOut": crate::mods::pops_out(&name) }))
                .collect();
            Ok(json_to_host(&serde_json::Value::Array(list)))
        })
        .function("openTile", |a| {
            let name = a.string(0)?;
            if !crate::mods::mod_name_ok(name) {
                return Err(HostError::new(format!("openTile: {name:?} isn't a mod's name")));
            }
            request(Request::OpenTile(name.to_owned()));
            Ok(HostValue::Null)
        })
        .function("quit", |_| {
            request(Request::Quit);
            Ok(HostValue::Null)
        })
        // Every field theme() gave before themes keeps its value (0036);
        // the rest is added (theme::for_mods). This mod's view: the theme
        // with its `mods` overrides, by the name it was loaded as (0039).
        .function("theme", move |_| Ok(json_to_host(&crate::theme::for_mod(&crate::theme::current(), &name, palette::p().dark))))
}
