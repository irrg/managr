//! Apps, agents and windows, and what mods share.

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

/// A value mods shared (`share()`), on the thread mods run on.
/// A provider's key (`spaces.current`) reads only as the current
/// provider shared it: what one it replaced left behind is gone.
fn shared(key: &str) -> Option<serde_json::Value> {
    if let Some(kind) = reserved_kind(key) {
        let by = SHARED_BY.with_borrow(|by| by.get(key).cloned());
        if by.is_none() || by != provider(kind) {
            return None;
        }
    }
    SHARED.with_borrow(|m| m.get(key).cloned())
}

/// The keys any mod may read without the `shared` capability (decision
/// 0043): the rail's own state that mods drawn in it follow (where the
/// rail is, the app it lights, a drag between app groups). A provider's
/// keys (`spaces.current`) are readable too. Every other key a mod you add
/// reads only if it shared it last itself, or declares `shared`.
pub const PUBLIC_KEYS: &[&str] = &["rail.frame", "lit", "app-drag", "app-drop"];

/// Whether `reader` may read `key` without the `shared` capability: a
/// public key, a provider's, one nobody shares now (null, nothing to
/// read) or one it shared last itself.
fn readable_without_shared(key: &str, reader: &str) -> bool {
    if PUBLIC_KEYS.contains(&key) || reserved_kind(key).is_some() {
        return true;
    }
    SHARED_BY.with_borrow(|by| by.get(key).is_none_or(|m| m == reader))
}

/// The kind of provider whose key this is (`spaces.current`: spaces).
pub(super) fn reserved_kind(key: &str) -> Option<&'static str> {
    KINDS.iter().copied().find(|k| key.strip_prefix(k).is_some_and(|rest| rest.starts_with('.')))
}

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let name = caller.name.clone();
    let gated = |op: &'static str| {
        let caller = caller.clone();
        move || gate(&caller, op)
    };
    let (agents_ok, focus_ok, badges_ok, hide_ok, quit_ok, close_ok, windows_ok, raise_ok, activate_ok) = (
        gated("agents"),
        gated("focusPane"),
        gated("dockBadges"),
        gated("hideApp"),
        gated("quitApp"),
        gated("closeTile"),
        gated("windows"),
        gated("raiseWindow"),
        gated("activateApp"),
    );
    let quitter = caller.clone();
    let hider = caller.clone();
    let mover = caller.clone();
    let reader = caller.clone();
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
        .function("closeTile", move |a| {
            close_ok()?;
            let pid = a.number(0)? as i64;
            // Only one of Managr's tiles: never any other process by pid.
            let tile = i32::try_from(pid).ok().and_then(crate::pin::bundle_of_pid).is_some_and(|b| b.starts_with(crate::tile::TILE_PREFIX));
            if !tile {
                return Err(HostError::new(format!("closeTile: process {pid} isn't one of Managr's tiles")));
            }
            let _ = std::process::Command::new("kill").arg(pid.to_string()).spawn();
            Ok(HostValue::Null)
        })
        .function("agents", move |_| {
            agents_ok()?;
            Ok(json_to_host(&serde_json::Value::Array(crate::agents::latest().iter().map(|a| a.to_json()).collect())))
        })
        .function("asksWaiting", |_| Ok(HostValue::Bool(crate::herdr_compat::mod_dir("asks").is_some() && crate::herdr_compat::asks_waiting())))
        .function("focusPane", move |a| {
            focus_ok()?;
            let terminal = a.string(0)?.to_owned();
            let _ = std::process::Command::new("herdr-app").args(["do", "pane.focus", "--terminal", &terminal]).spawn();
            let _ = std::process::Command::new("open").args(["-a", "Herdr"]).spawn();
            Ok(HostValue::Null)
        })
        .async_function("dockBadges", move |_| {
            badges_ok()?;
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::dock::badges());
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the Dock read was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::Array(list.into_iter().map(|(name, badge)| HostObject::new().field("name", name).field("badge", badge).into()).collect()))
            })
        })
        .function("activateApp", move |a| {
            activate_ok()?;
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
        .function("hideApp", move |a| {
            hide_ok()?;
            let bundle = a.string(0)?;
            // Hiding Managr hides the rail: only Managr's own mods (MAN-39).
            if crate::pin::is_managr(bundle) {
                crate::privileged::trusted_only(&hider, "hide Managr").map_err(HostError::new)?;
            }
            crate::pin::app_command(bundle, crate::pin::AppCommand::Hide);
            Ok(HostValue::Null)
        })
        .function("quitApp", move |a| {
            quit_ok()?;
            let bundle = a.string(0)?;
            // Not Managr itself: quit() is only Managr's own mods' (MAN-39).
            if crate::pin::is_managr(bundle) {
                crate::privileged::trusted_only(&quitter, "quit Managr").map_err(HostError::new)?;
            }
            crate::pin::app_command(bundle, crate::pin::AppCommand::Quit);
            Ok(HostValue::Null)
        })
        // Managr's own window reader: each regular app's standard windows.
        .function("windows", move |_| {
            windows_ok()?;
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
        .function("raiseWindow", move |a| {
            raise_ok()?;
            Ok(HostValue::Bool(crate::windows::raise(a.number(0)? as u32)))
        })
        .function("shared", move |a| {
            let key = a.string(0)?;
            // A built-in drawn inside a mod of yours reads only public keys.
            let public = PUBLIC_KEYS.contains(&key) || reserved_kind(key).is_some();
            if !(public || (!reader.capped && readable_without_shared(key, &reader.name))) {
                gate(&reader, crate::privileged::READ_SHARED)?;
            }
            Ok(shared(key).map(|v| json_to_host(&v)).unwrap_or(HostValue::Null))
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
            // A provider's keys (`spaces.current`) are its alone: no other
            // mod can say what the spaces are.
            if let Some(kind) = reserved_kind(&key)
                && provider(kind).as_deref() != Some(name.as_str())
            {
                if value.is_null() {
                    return Ok(HostValue::Null);
                }
                return Err(HostError::new(format!("only the {kind} provider shares {key} (\"provides\": \"{kind}\" in its mod.json, switched on)")));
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
        // A mod's length along the rail as a section (its mod.json's
        // `length`, in points at the standard icon size), or null.
        .function("modLength", |a| {
            let len = manifest(a.string(0)?).get("length").and_then(|v| v.as_f64()).filter(|v| v.is_finite() && *v > 0.);
            Ok(len.map_or(HostValue::Null, HostValue::from))
        })
        .function("hasIcon", |a| Ok(HostValue::Bool(crate::assets::has_icon(a.string(0)?))))
        // A time zone at a moment, from macOS's database (zone.rs): zone
        // null for this Mac's, at omitted for now.
        .function("zoneTime", |a| {
            let zone = match a.get(0) {
                None | Some(HostValue::Null) => None,
                Some(v) => Some(v.as_str().ok_or_else(|| HostError::new("zoneTime(): zone must be a name like \"Asia/Tokyo\", or null"))?.to_string()),
            };
            let at = match a.get(1) {
                None | Some(HostValue::Null) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or_default(),
                Some(v) => v.as_number().ok_or_else(|| HostError::new("zoneTime(): at must be a time in milliseconds, like Date.now()"))?,
            };
            let z = crate::zone::zone_time(zone.as_deref(), at).map_err(HostError::new)?;
            Ok(HostObject::new().field("offset", z.offset).field("abbreviation", z.abbreviation).field("dst", z.dst).field("name", z.name).into())
        })
        .function("moveWindow", move |_| {
            crate::privileged::own_window(&mover, "moveWindow").map_err(HostError::new)?;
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
    fn providers_keys_are_reserved() {
        assert_eq!(reserved_kind("spaces.current"), Some("spaces"));
        assert_eq!(reserved_kind("spacesx"), None);
        assert_eq!(reserved_kind("lit"), None);
    }

    #[test]
    fn a_providers_key_reads_only_from_the_provider() {
        put("spaces.current", "not-a-provider");
        assert_eq!(shared("spaces.current"), None);
        SHARED_BY.with_borrow_mut(|m| m.remove("spaces.current"));
        assert_eq!(shared("spaces.current"), None);
        SHARED.with_borrow_mut(|m| m.remove("spaces.current"));
    }

    #[test]
    fn mods_you_add_read_public_keys_and_their_own_without_shared() {
        put("rail.frame", "rail");
        put("lit", "apps");
        put("spaces.current", "spaces");
        put("wifi.history", "wifi");
        put("mine.notes", "my-mod");
        for key in ["rail.frame", "lit", "app-drag", "app-drop", "spaces.current", "mine.notes", "nobody.shares"] {
            assert!(readable_without_shared(key, "my-mod"), "{key}");
        }
        // Another mod's: only with `shared` (decision 0043).
        assert!(!readable_without_shared("wifi.history", "my-mod"));
        assert!(readable_without_shared("wifi.history", "wifi"));
        // Through the host module: refused, then read once declared.
        let dir = std::env::temp_dir().join(format!("managr-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mod.json"), "{}").unwrap();
        let caller = crate::privileged::Caller { name: "my-mod".into(), trusted: false, capped: false, embedded: false, dir: dir.clone() };
        let m = register(HostModule::new("managr"), caller);
        let key = |k: &str| herdr_shell::HostArguments::new([HostValue::Str(k.into())]);
        let e = m.call("shared", &key("wifi.history")).err().expect("refused");
        assert!(e.message().contains("\"shared\""), "{}", e.message());
        assert!(m.call("shared", &key("lit")).is_ok());
        assert!(m.call("windows", &herdr_shell::HostArguments::new([])).err().expect("refused").message().contains("\"windows\""));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("mod.json"), serde_json::json!({ "capabilities": [{ "name": "shared", "why": "Reads its sibling's notes." }] }).to_string()).unwrap();
        assert!(m.call("shared", &key("wifi.history")).is_ok());
        for k in ["rail.frame", "lit", "spaces.current", "wifi.history", "mine.notes"] {
            SHARED.with_borrow_mut(|m| m.remove(k));
            SHARED_BY.with_borrow_mut(|m| m.remove(k));
        }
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
