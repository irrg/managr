//! What only the managr-preferences mod may call.

use super::*;

/// What saveModSettings answers when the block changed while being edited.
const CHANGED_UNDER_YOU: &str = "This block changed since you started editing it (a drag, or another edit). Save again to keep yours, or Revert to see the file's.";

/// What only the managr-preferences mod may call: the mods and their
/// settings, switches and copies, Managr's permissions, relaunching.
pub(super) fn register(m: HostModule) -> HostModule {
    m
        .function("modList", |_| {
            let mut names = names();
            names.sort_by_key(|n| (!is_fixed(n), n.clone()));
            let list: Vec<serde_json::Value> = names
                .iter()
                .map(|name| {
                    let built_in = builtin_dir().join(name).join("mod.json").is_file();
                    let mut notes = vec![
                        match (is_yours(name), built_in) {
                            (true, true) => "Your copy of a built-in mod",
                            (true, false) => "Yours",
                            _ => "Built in",
                        }
                        .to_string(),
                    ];
                    if is_service(name) {
                        notes.push("Runs without drawing anything".into());
                    } else if is_host(name) {
                        notes.push("A place mods go".into());
                    } else if is_fixed(name) {
                        notes.push("Part of Managr: always on".into());
                    }
                    if let Some(v) = newer_spec(name) {
                        notes.push(format!("Written for mod spec {v}, newer than this Managr"));
                    }
                    if let Some(stack) = stack(name) {
                        notes.push(format!("Made of {}", stack.join(", ")));
                    }
                    notes.extend(placements(name));
                    serde_json::json!({
                        "name": name,
                        "title": title(name).unwrap_or_else(|| name.clone()),
                        "icon": icon(name).filter(|i| crate::assets::has_icon(i)).unwrap_or_else(|| "blocks".into()),
                        "fixed": is_fixed(name),
                        "enabled": is_enabled(name),
                        "builtIn": built_in,
                        "yours": is_yours(name),
                        "notes": notes,
                    })
                })
                .collect();
            Ok(json_to_host(&serde_json::Value::Array(list)))
        })
        .function("setModEnabled", |a| {
            let (name, on) = (a.string(0)?.to_owned(), a.boolean(1)?);
            if !is_fixed(&name) {
                set_enabled(&name, on);
            }
            Ok(HostValue::Null)
        })
        .function("modSettings", |a| Ok(HostValue::Str(settings_document(a.string(0)?))))
        .function("saveModSettings", |a| {
            let name = a.string(0)?;
            // Changed since the editor loaded it (a drag, another window):
            // say so instead of overwriting it.
            if let Ok(loaded) = a.string(2)
                && settings_document(name) != loaded
            {
                return Ok(HostValue::Str(CHANGED_UNDER_YOU.into()));
            }
            Ok(match crate::settings::save_block(name, a.string(1)?) {
                Ok(()) => HostValue::Null,
                Err(e) => HostValue::Str(e),
            })
        })
        .function("checkSettings", |a| {
            Ok(match crate::settings::parse(a.string(0)?) {
                Ok(_) => HostValue::Null,
                Err(e) => HostValue::Str(e),
            })
        })
        .function("settingsChanged", |_| {
            let ms = crate::settings::stamp()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0., |d| d.as_millis() as f64);
            Ok(HostValue::from(ms))
        })
        .function("settingsProblem", |_| Ok(crate::settings::problem().map_or(HostValue::Null, HostValue::Str)))
        .function("copyMod", |a| {
            Ok(match copy_builtin(a.string(0)?) {
                Ok(dir) => {
                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                    HostValue::Null
                }
                Err(e) => HostValue::Str(e),
            })
        })
        .function("dropModCopy", |a| Ok(drop_copy(a.string(0)?).err().map_or(HostValue::Null, HostValue::Str)))
        .function("revealMod", |a| {
            let dir = match a.string(0) {
                Ok(name) if !name.is_empty() => user_dir().join(name),
                _ => user_dir(),
            };
            let _ = std::fs::create_dir_all(user_dir());
            let _ = std::process::Command::new("open").arg(&dir).spawn();
            Ok(HostValue::Null)
        })
        // Off the UI thread: it asks each running helper, which can be slow.
        .async_function("permissions", |_| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
            // Managr's own (as it publishes them: this may be a tile's app),
            // then each mod helper's, asked if it's running.
            let now = crate::permissions::published(false);
            let launch = crate::permissions::published(true);
            let own: Vec<serde_json::Value> = now
                .iter()
                .map(|p| {
                    // Allowed since Managr started: the window engine only
                    // picks that up on a fresh start.
                    let needs = p.status == crate::permissions::Status::Allowed
                        && launch.iter().any(|l| l.title == p.title && l.status != p.status);
                    serde_json::json!({
                        "title": p.title, "why": p.why, "status": p.status.key(), "label": p.status.label(),
                        "settingsUrl": p.settings_url, "needsRelaunch": needs,
                    })
                })
                .collect();
            let mut groups = vec![serde_json::json!({ "app": "Managr", "running": true, "permissions": own })];
            for (id, app) in crate::broker::helpers() {
                let asked = crate::broker::ask_running(&id, serde_json::json!({ "op": "permissions" }));
                groups.push(serde_json::json!({ "app": app, "mod": id, "running": asked.is_some(), "permissions": asked.unwrap_or(serde_json::json!([])) }));
            }
                let _ = tx.send_blocking(serde_json::Value::Array(groups));
            });
            Ok(async move {
                let groups = rx.recv().await.map_err(|_| HostError::new("the permissions check was lost"))?;
                Ok(json_to_host(&groups))
            })
        })
        .function("openSystemSettings", |a| {
            let url = a.string(0)?;
            if url.starts_with("x-apple.systempreferences:") {
                crate::permissions::open_settings(url);
            }
            Ok(HostValue::Null)
        })
        .function("relaunchManagr", |_| {
            crate::pin::relaunch_managr();
            Ok(HostValue::Null)
        })
}
