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
                    if provides(name).is_some() {
                        notes.push(if provider("spaces").as_deref() == Some(name.as_str()) { "Gives the rail its spaces".into() } else { "Can give the rail spaces".into() });
                    }
                    if let Some(other) = id_clash(name) {
                        notes.push(id_clash_message(name, &other));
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
                        // Its own app in ~/Applications/Managr (launchable.rs),
                        // by the bundle id the rail keeps it by.
                        "launch": name != PREFERENCES && manifest(name).get("launch").and_then(|x| x.as_bool()) == Some(true),
                        "app": crate::tile::bundle_id(name),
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
                Ok(block) => match a.string(1) {
                    Ok(name) => crate::settings::block_problem(name, &block).map_or(HostValue::Null, HostValue::Str),
                    Err(_) => HostValue::Null,
                },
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
        .function("themeProblem", |_| Ok(crate::theme::problem().map_or(HostValue::Null, HostValue::Str)))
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
        .function("removeMod", |a| Ok(remove_mod(a.string(0)?).err().map_or(HostValue::Null, HostValue::Str)))
        .function("revealMod", |a| {
            let dir = match a.string(0) {
                Ok(name) if !name.is_empty() => user_dir().join(name),
                _ => user_dir(),
            };
            let _ = crate::paths::real_dir(&user_dir());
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
        // Writing mods with AI (install.rs, new_mod.rs): each writes only
        // when Preferences calls it, on your click.
        .function("skillStatus", |_| Ok(json_to_host(&skill_status_now())))
        .function("installSkill", |a| {
            let replace = a.boolean(0).unwrap_or(false);
            Ok(crate::install::install_skill(&crate::install::home(), replace).err().map_or(HostValue::Null, HostValue::Str))
        })
        // Off the UI thread: it asks your shell for its PATH.
        .async_function("cliStatus", |_| {
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(cli_status_now());
            });
            Ok(async move {
                let status = rx.recv().await.map_err(|_| HostError::new("the check was lost"))?;
                Ok(json_to_host(&status))
            })
        })
        .function("installCli", |a| {
            let replace = a.boolean(0).unwrap_or(false);
            let done = crate::install::program().and_then(|program| crate::install::install_link(&crate::install::home(), &program, replace));
            Ok(done.err().map_or(HostValue::Null, HostValue::Str))
        })
        .function("newMod", |a| {
            let name = a.string(0)?.trim().to_string();
            let built_in = |n: &str| builtin_dir().join(n).join("mod.json").is_file() || n == PREFERENCES;
            let answer = match crate::new_mod::create(&user_dir(), &name, &built_in) {
                Ok(dir) => {
                    let program = crate::install::program().unwrap_or_else(|_| std::path::PathBuf::from("/Applications/Managr.app/Contents/MacOS/managr"));
                    serde_json::json!({ "name": name, "path": dir.display().to_string(), "prompt": crate::new_mod::prompt(&dir, &crate::paths::config(), &program) })
                }
                Err(e) => serde_json::json!({ "error": e }),
            };
            Ok(json_to_host(&answer))
        })
        // The page Managr was asked to open Preferences at, once.
        .function("preferencesPage", |_| Ok(crate::prefs::take_page().map_or(HostValue::Null, HostValue::Str)))
        // A mod of yours in Terminal, at its folder.
        .function("openInTerminal", |a| {
            let name = a.string(0)?;
            plain_name(name).map_err(HostError::new)?;
            let dir = user_dir().join(name);
            if dir.is_dir() {
                let _ = std::process::Command::new("open").args(["-a", "Terminal"]).arg(&dir).spawn();
            }
            Ok(HostValue::Null)
        })
}

/// The skill's state, for Preferences.
fn skill_status_now() -> serde_json::Value {
    let home = crate::install::home();
    let status = crate::install::skill_status(&home);
    let why = match &status {
        crate::install::Skill::Blocked(why) => Some(why.clone()),
        _ => None,
    };
    serde_json::json!({ "state": status.key(), "path": crate::install::tilde(&crate::install::skill_dir(&home).join("SKILL.md"), &home), "why": why })
}

/// The command's state, for Preferences: the link, and whether a new
/// terminal finds `~/.local/bin` (None: couldn't tell).
fn cli_status_now() -> serde_json::Value {
    use crate::install::{Link, home, link_path, link_status, on_path, path_line, program, shell_path, tilde};
    let home = home();
    let path = tilde(&link_path(&home), &home);
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let (rc, line) = path_line(&shell);
    let on = shell_path().map(|p| on_path(&p, &home));
    match program() {
        Err(why) => serde_json::json!({ "state": "unavailable", "path": path, "why": why, "onPath": on, "rcFile": rc, "line": line }),
        Ok(program) => {
            let status = link_status(&home, &program);
            let target = match &status {
                Link::Elsewhere(t) | Link::Stale(t) => Some(t.display().to_string()),
                _ => None,
            };
            serde_json::json!({ "state": status.key(), "path": path, "target": target, "program": program.display().to_string(), "onPath": on, "rcFile": rc, "line": line })
        }
    }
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
            let needs = needs_relaunch(p, &launch);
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
                "settingsUrl": p.settings_url, "needsRelaunch": needs, "mods": users,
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

/// Whether a permission allowed since Managr started waits on a fresh
/// start. Location and window access apply at once: Location is asked for
/// in a running Managr, and the window reader checks its access on every
/// pass (MAN-31).
fn needs_relaunch(p: &crate::permissions::Permission, launch: &[crate::permissions::Permission]) -> bool {
    p.status == crate::permissions::Status::Allowed && !matches!(p.key.as_str(), "location" | "accessibility") && launch.iter().any(|l| l.key == p.key && l.status != p.status)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::{Permission, Status};

    fn perm(key: &str, status: Status) -> Permission {
        Permission { key: key.into(), title: String::new(), why: String::new(), if_not: String::new(), status, settings_url: String::new() }
    }

    #[test]
    fn window_access_and_location_never_wait_on_a_relaunch() {
        for key in ["accessibility", "location"] {
            assert!(!needs_relaunch(&perm(key, Status::Allowed), &[perm(key, Status::Denied)]), "{key}");
        }
        assert!(needs_relaunch(&perm("screenRecording", Status::Allowed), &[perm("screenRecording", Status::NotAsked)]));
        assert!(!needs_relaunch(&perm("screenRecording", Status::Allowed), &[perm("screenRecording", Status::Allowed)]));
    }
}
