//! Apps, agents, spaces and windows, and what mods share.

use super::*;

thread_local! {
    /// What mods share with each other while Managr runs (`share()`).
    static SHARED: std::cell::RefCell<std::collections::HashMap<String, serde_json::Value>> = std::cell::RefCell::default();
    /// Which mod last shared each key, so a mod switched off takes what it
    /// shared with it.
    static SHARED_BY: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::default();
}

/// Clears the values a mod (by name) was the last to share: it was switched
/// off, so readers fall back now rather than once the value is stale.
pub fn unshare_from(name: &str) {
    let keys: Vec<String> = SHARED_BY.with_borrow(|by| by.iter().filter(|(_, m)| *m == name).map(|(k, _)| k.clone()).collect());
    for key in keys {
        SHARED.with_borrow_mut(|m| m.remove(&key));
        SHARED_BY.with_borrow_mut(|by| by.remove(&key));
    }
}

/// A value mods shared (`share()`), for Managr's own chores; on the thread
/// mods run on.
pub fn shared(key: &str) -> Option<serde_json::Value> {
    SHARED.with_borrow(|m| m.get(key).cloned())
}

pub(super) fn register(m: HostModule, name: String) -> HostModule {
    m
        .function("apps", |_| {
            let list: Vec<HostValue> = crate::pin::running()
                .into_iter()
                .map(|a| {
                    HostObject::new()
                        .field("name", a.name)
                        .field("icon", crate::icons::asset_path(&a.bundle, 40.))
                        .field("helper", crate::pin::is_system_helper(&a.bundle))
                        .field("bundle", a.bundle)
                        .field("active", a.active)
                        .field("hidden", a.hidden)
                        .into()
                })
                .collect();
            Ok(HostValue::Array(list))
        })
        // Null when the app has no icon to show (draw its initials instead).
        .function("appIcon", |a| {
            let points = a.number(1).unwrap_or(40.);
            let path = crate::icons::asset_path(a.string(0)?, points);
            Ok(if crate::icons::asset(&path).is_some() { HostValue::Str(path) } else { HostValue::Null })
        })
        .function("tileOf", |a| {
            let title = a.string(0)?;
            Ok(match by_tile_title(title) {
                Some(name) => json_to_host(&serde_json::json!({
                    "name": name,
                    "title": title.strip_prefix("Managr · ").unwrap_or(title),
                    "icon": icon(&name).filter(|i| crate::assets::has_icon(i)).unwrap_or_else(|| "app-window".into()),
                })),
                None => HostValue::Null,
            })
        })
        .function("closeTile", |a| {
            let pid = a.number(0)? as i64;
            let _ = std::process::Command::new("kill").arg(pid.to_string()).spawn();
            Ok(HostValue::Null)
        })
        .function("agents", |_| Ok(json_to_host(&serde_json::Value::Array(crate::agents::latest().iter().map(|a| a.to_json()).collect()))))
        .function("asksWaiting", |_| Ok(HostValue::Bool(crate::herdr_compat::mod_dir("asks").is_some() && crate::herdr_compat::asks_waiting())))
        .function("focusPane", |a| {
            let terminal = a.string(0)?.to_owned();
            let _ = std::process::Command::new("herdr-app").args(["do", "pane.focus", "--terminal", &terminal]).spawn();
            let _ = std::process::Command::new("open").args(["-a", "Herdr"]).spawn();
            Ok(HostValue::Null)
        })
        .async_function("dockBadges", |_| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::dock::badges());
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the Dock read was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::Array(list.into_iter().map(|(name, badge)| HostObject::new().field("name", name).field("badge", badge).into()).collect()))
            })
        })
        .function("activateApp", |a| {
            // `open` sends the reopen event, so an app with no windows opens one.
            let _ = std::process::Command::new("open").args(["-b", a.string(0)?]).spawn();
            Ok(HostValue::Null)
        })
        .function("appName", |a| Ok(HostValue::Str(crate::pinned::app(a.string(0)?).name)))
        .function("revealApp", |a| {
            if let Some(path) = crate::pin::app_path(a.string(0)?) {
                let _ = std::process::Command::new("open").args(["-R", &path]).spawn();
            }
            Ok(HostValue::Null)
        })
        .function("hideApp", |a| {
            crate::pin::app_command(a.string(0)?, crate::pin::AppCommand::Hide);
            Ok(HostValue::Null)
        })
        .function("quitApp", |a| {
            crate::pin::app_command(a.string(0)?, crate::pin::AppCommand::Quit);
            Ok(HostValue::Null)
        })
        .function("spaces", |_| {
            Ok(match crate::wm::latest() {
                Some(list) => json_to_host(&serde_json::to_value(list).unwrap_or_default()),
                None => HostValue::Null,
            })
        })
        // Managr's own window reader: each regular app's standard windows.
        .function("windows", |_| {
            let front = crate::pin::frontmost_pid();
            let list = crate::windows::latest();
            Ok(HostValue::Array(
                list.iter()
                    .map(|w| {
                        HostObject::new()
                            .field("id", w.id as f64)
                            .field("pid", w.pid as f64)
                            .field("bundle", w.bundle.clone())
                            .field("app", w.app.clone())
                            .field("title", w.title.clone())
                            .field(
                                "frame",
                                HostObject::new().field("x", w.frame.x).field("y", w.frame.y).field("width", w.frame.width).field("height", w.frame.height),
                            )
                            .field("minimized", w.minimized)
                            .field("focused", w.main && Some(w.pid) == front)
                            .into()
                    })
                    .collect(),
            ))
        })
        .function("raiseWindow", |a| Ok(HostValue::Bool(crate::windows::raise(a.number(0)? as u32))))
        .function("shared", |a| {
            let key = a.string(0)?;
            Ok(SHARED.with_borrow(|m| m.get(key).map(json_to_host)).unwrap_or(HostValue::Null))
        })
        .function("share", move |a| {
            let key = a.string(0)?.to_owned();
            let value = host_to_json(a.value(1)?);
            // A mod switched off shares nothing more: its copy can run on
            // for a frame or so after it unloads, and what it shared then
            // would outlive it.
            if !value.is_null() && !is_enabled(&name) {
                return Ok(HostValue::Null);
            }
            SHARED_BY.with_borrow_mut(|by| if value.is_null() { by.remove(&key) } else { by.insert(key.clone(), name.clone()) });
            SHARED.with_borrow_mut(|m| if value.is_null() { m.remove(&key) } else { m.insert(key, value) });
            Ok(HostValue::Null)
        })
        .function("modEnabled", |a| Ok(HostValue::Bool(is_enabled(a.string(0)?))))
        .function("appOrder", |_| Ok(json_to_host(&serde_json::json!(crate::order::load()))))
        .function("setAppOrder", |a| {
            let list: Vec<String> = match host_to_json(a.value(0)?) {
                serde_json::Value::Array(l) => l.into_iter().filter_map(|v| v.as_str().map(String::from)).collect(),
                _ => return Err(HostError::new("setAppOrder takes a list of bundle ids")),
            };
            crate::order::save(&list);
            Ok(HostValue::Null)
        })
        .function("modTitle", |a| {
            let name = a.string(0)?;
            Ok(HostValue::Str(title(name).unwrap_or_else(|| name.to_string())))
        })
        .function("openSurfaceKey", |a| Ok(crate::surface::open_under(a.string(0)?).map(HostValue::Str).unwrap_or(HostValue::Null)))
        .function("hasIcon", |a| Ok(HostValue::Bool(crate::assets::has_icon(a.string(0)?))))
        .function("lastSpaces", |_| Ok(json_to_host(&crate::state::get("last_space").unwrap_or_else(|| serde_json::json!({})))))
        .function("setGaps", |a| {
            let n = |i: usize| -> Result<u32, HostError> { Ok(a.number(i)?.max(0.).round() as u32) };
            crate::spaces::set_rail_gap(n(0)?, n(1)?, n(2)?);
            Ok(HostValue::Null)
        })
        .function("windowEngineStatus", |_| Ok(crate::background::wm_status().map(HostValue::Str).unwrap_or(HostValue::Null)))
        .function("managed", |_| Ok(HostValue::Bool(crate::wm::managed_now())))
        .function("setManaged", |a| {
            crate::wm::set_managed(a.boolean(0)?);
            Ok(HostValue::Null)
        })
        .function("switchSpace", |a| {
            let index = a.number(0)? as usize;
            crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)));
            Ok(HostValue::Null)
        })
        .function("moveWindowToSpace", |a| {
            let (server_id, index) = (a.number(0)? as u32, a.number(1)? as usize);
            crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::MoveWindowToWorkspace {
                workspace: rift_client::WorkspaceSelector::Index(index),
                follow: false,
                window_id: Some(server_id),
            }));
            Ok(HostValue::Null)
        })
        .function("focusWindow", |a| {
            // A window from spaces(): its id ({pid, idx}) and server id.
            let w = a.value(0)?;
            let id = w.get("id").ok_or_else(|| HostError::new("focusWindow needs a window from spaces()"))?;
            let n = |k: &str| id.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("the window's id needs {k}")));
            let window_id = rift_client::WindowId { pid: n("pid")? as i32, idx: n("idx")? as u32 };
            let window_server_id = w.get("window_server_id").and_then(|v| v.as_number()).map(|v| v as u32);
            crate::wm::command(rift_client::RiftCommand::Reactor(rift_client::ReactorCommand::FocusWindow { window_id, window_server_id }));
            Ok(HostValue::Null)
        })
        .function("moveWindow", |_| {
            herdr_shell::with_current(|window, _| window.start_window_move());
            Ok(HostValue::Null)
        })
        // Which mod the routes (the rail's or popover's `routes` setting)
        // give an app, skipping switched-off mods; null for none.
        .function("route", |a| {
            let place = match a.string(1)? {
                "rail" => Place::Rail,
                "popover" => Place::Popover,
                other => return Err(HostError::new(format!("route: no place {other:?} (rail or popover)"))),
            };
            Ok(for_app(a.string(0)?, place).map(HostValue::Str).unwrap_or(HostValue::Null))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(key: &str, by: &str) {
        SHARED.with_borrow_mut(|m| m.insert(key.into(), serde_json::json!({ "index": 1 })));
        SHARED_BY.with_borrow_mut(|m| m.insert(key.into(), by.into()));
    }

    #[test]
    fn a_switched_off_mod_takes_what_it_shared() {
        put("spaces.current", "spaces");
        put("lit", "rail");
        unshare_from("spaces");
        assert_eq!(shared("spaces.current"), None);
        assert!(shared("lit").is_some());
        // Nothing left to take: fine.
        unshare_from("spaces");
    }
}
