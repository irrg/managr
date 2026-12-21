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
                    let described = describes(name);
                    if !described.is_empty() {
                        notes.push(format!("Describes menu bar items: {}", described.iter().map(|b| app_words(b)).collect::<Vec<_>>().join(", ")));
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
                let _ = tx.send_blocking(permissions_now());
            });
            Ok(async move {
                let all = rx.recv().await.map_err(|_| HostError::new("the permissions check was lost"))?;
                Ok(json_to_host(&all))
            })
        })
        // Shows Managr's Open panel for the menu bar's settings file (in
        // Managr, which keeps the access).
        .function("allowMenuBarFile", |_| {
            std::thread::spawn(|| {
                if let Err(e) = crate::broker::call_managr(crate::mods::PREFERENCES, serde_json::json!({ "op": "allowMenuBarFile" }), Some(std::time::Duration::from_secs(5))) {
                    eprintln!("managr: cannot ask Managr for the Open panel: {e}");
                }
            });
            Ok(HostValue::Null)
        })
        .function("openSystemSettings", |a| {
            let url = a.string(0)?;
            if url.starts_with("x-apple.systempreferences:") {
                crate::permissions::open_settings(url);
            }
            Ok(HostValue::Null)
        })
        // Moves a helper app no mod uses now to the Trash (only those).
        .function("deleteHelper", |a| {
            let app = a.string(0)?;
            if !unused_helpers().iter().any(|u| u == app) {
                return Ok(HostValue::Str(format!("{app} is still used by a mod")));
            }
            Ok(crate::broker::trash_helper(app).err().map_or(HostValue::Null, HostValue::Str))
        })
        .function("relaunchManagr", |_| {
            crate::pin::relaunch_managr();
            Ok(HostValue::Null)
        })
}

/// Managr's permissions (as it publishes them: this may be a tile's app),
/// each with the built-in mods that use it; then the helpers of mods you
/// added, asked if running; then helpers no mod of yours uses any more.
fn permissions_now() -> serde_json::Value {
    let now = crate::permissions::published(false);
    let launch = crate::permissions::published(true);
    let built_in: Vec<(String, Vec<(String, Option<String>)>)> = names()
        .into_iter()
        .filter(|n| is_trusted(n))
        .map(|n| (title(&n).unwrap_or_else(|| n.clone()), capability_reasons(&n)))
        .collect();
    let managr: Vec<serde_json::Value> = now
        .iter()
        .map(|p| {
            // Allowed since Managr started: it only picks that up on a
            // fresh start.
            let needs = p.status == crate::permissions::Status::Allowed
                && p.key != crate::permissions::MENU_BAR_FILE
                // Location applies at once (asked for in a running Managr).
                && p.key != "location"
                && launch.iter().any(|l| l.key == p.key && l.status != p.status);
            // Each mod using it, with what it does with it.
            let users: Vec<serde_json::Value> = built_in
                .iter()
                .filter_map(|(t, caps)| {
                    let (_, why) = caps.iter().find(|(c, _)| crate::permissions::uses(c, &p.key))?;
                    Some(serde_json::json!({ "title": t, "why": why }))
                })
                .collect();
            serde_json::json!({
                "key": p.key, "title": p.title, "why": p.why, "ifNot": p.if_not, "status": p.status.key(), "label": p.status.label(),
                "settingsUrl": p.settings_url, "action": p.action, "needsRelaunch": needs, "mods": users,
            })
        })
        .collect();
    let (mut helpers, mut unused) = (Vec::new(), Vec::new());
    for (id, app) in crate::broker::helpers() {
        let mine = helper_user(&id);
        match mine {
            Some(name) => {
                let asked = crate::broker::ask_running(&id, serde_json::json!({ "op": "permissions" }));
                helpers.push(serde_json::json!({
                    "app": app, "mod": name, "title": title(&name).unwrap_or_else(|| name.clone()), "capabilities": capability_reasons(&name).into_iter().map(|(c, why)| serde_json::json!({ "name": c, "why": why })).collect::<Vec<_>>(),
                    "running": asked.is_some(), "permissions": asked.unwrap_or(serde_json::json!([])),
                }));
            }
            None => unused.push(app),
        }
    }
    serde_json::json!({ "managr": managr, "helpers": helpers, "unused": unused })
}

/// The mod you added that uses the helper with id `id`, if any (a
/// built-in's old helper has none: built-ins use Managr's permissions).
fn helper_user(id: &str) -> Option<String> {
    names().into_iter().find(|n| n.replace('_', "-") == id && !is_trusted(n))
}

/// The helper apps no mod uses now, by name.
fn unused_helpers() -> Vec<String> {
    crate::broker::helpers().into_iter().filter(|(id, _)| helper_user(id).is_none()).map(|(_, app)| app).collect()
}
