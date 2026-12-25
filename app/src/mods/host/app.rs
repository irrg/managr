//! Managr itself: window controls, Preferences, tiles, quitting, the theme.

use super::*;

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let name = caller.name.clone();
    let closer = caller.clone();
    let opener = caller.clone();
    m
        // Window controls, for title bar mods. Closing waits for the current
        // event to finish: the window can't go away under its own handler.
        // A mod you add closes only a window of its own: never the rail it's
        // a section of, or a popover it's drawn in (MAN-39).
        .function("closeWindow", move |_| {
            crate::privileged::own_window(&closer, "closeWindow").map_err(HostError::new)?;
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
        .function("openTile", move |a| {
            let name = a.string(0)?;
            if !crate::mods::mod_name_ok(name) {
                return Err(HostError::new(format!("openTile: {name:?} isn't a mod's name")));
            }
            // Only a mod that's there and on: one switched off stays off,
            // whoever asks (MAN-39).
            if !exists(name) || !is_enabled(name) {
                return Err(HostError::new(format!("openTile: {name} isn't a mod that's on")));
            }
            // A mod you add opens only what tiles() lists (launchable mods):
            // never setup, the rail or a popover as a tile of their own,
            // where they'd run with Managr's grants (MAN-39).
            if !crate::privileged::is_trusted_now(&opener) && !launchable().iter().any(|(n, _)| n == name) {
                return Err(HostError::new(format!("openTile: {name} doesn't open as a tile")));
            }
            request(Request::OpenTile(name.to_owned()));
            Ok(HostValue::Null)
        })
        // Quitting Managr is only Managr's own mods' (the Preferences item's
        // Quit): a mod you add closes its own window instead (MAN-39).
        .function("quit", move |_| {
            crate::privileged::trusted_only(&caller, "quit Managr: closeWindow() closes a window of its own").map_err(HostError::new)?;
            request(Request::Quit);
            Ok(HostValue::Null)
        })
        // Every field theme() gave before themes keeps its value (0036);
        // the rest is added (theme::for_mods). This mod's view: the theme
        // with its `mods` overrides, by the name it was loaded as (0039).
        .function("theme", move |_| Ok(json_to_host(&crate::theme::for_mod(&crate::theme::current(), &name, palette::p().dark))))
}
