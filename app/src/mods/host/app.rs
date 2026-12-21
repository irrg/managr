//! Managr itself: window controls, Preferences, tiles, quitting, the theme.

use super::*;

pub(super) fn register(m: HostModule) -> HostModule {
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
        .function("openPreferences", |_| {
            request(Request::Preferences);
            Ok(HostValue::Null)
        })
        // The mods that open as tiles (on), and opening one.
        .function("tiles", |_| {
            let list: Vec<serde_json::Value> = launchable()
                .into_iter()
                .filter(|(n, _)| is_enabled(n))
                .map(|(name, title)| serde_json::json!({ "name": name, "title": title }))
                .collect();
            Ok(json_to_host(&serde_json::Value::Array(list)))
        })
        .function("openTile", |a| {
            request(Request::OpenTile(a.string(0)?.to_owned()));
            Ok(HostValue::Null)
        })
        // The battery's charge, or null on a Mac without one.
        .function("battery", |_| {
            Ok(match crate::battery::read() {
                Some(b) => HostObject::new().field("percent", b.percent).field("charging", b.charging).field("plugged", b.plugged).into(),
                None => HostValue::Null,
            })
        })
        // What describer mods say about menu bar items (describers.rs):
        // pure JS in runtimes of their own, waited on 50 ms at most, so any mod may ask.
        .function("describeItems", |a| {
            let items = match host_to_json(a.value(0)?) {
                serde_json::Value::Array(list) => list,
                _ => return Err(HostError::new("describeItems takes a list of items")),
            };
            Ok(json_to_host(&serde_json::Value::Array(describe_items(&items))))
        })
        // Only opens the pane; any mod may.
        .function("openAccessibilitySettings", |_| {
            crate::permissions::open_settings("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
            Ok(HostValue::Null)
        })
        .function("quit", |_| {
            request(Request::Quit);
            Ok(HostValue::Null)
        })
        .function("theme", |_| {
            let p = palette::p();
            Ok(HostObject::new()
                .field("dark", p.dark)
                .field("rail", hex(p.rail))
                .field("column", hex(p.column))
                .field("fg", hex(p.fg))
                .field("muted", hex(p.muted))
                .field("dim", hex(p.dim))
                .field("border", hex(p.border))
                .field("tile", hex(crate::ui::tile_current()))
                .field("alert", format!("#{:06x}", crate::ui::ALERT))
                .field("quiet", format!("#{:06x}", crate::ui::QUIET_BADGE))
                .field("onAlert", "#ffffff")
                .into())
        })
}
