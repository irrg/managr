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
                        // One line under its title (mod.json's `description`).
                        "description": manifest(name).get("description").and_then(|d| d.as_str()).map(String::from),
                        // What stopped it, if anything: its `.error`, or its
                        // mod.json's problems (Preferences › Mods › Needs a look).
                        "problem": mod_problem(name),
                        "icon": icon(name).filter(|i| crate::assets::has_icon(i)).unwrap_or_else(|| "blocks".into()),
                        "fixed": is_fixed(name),
                        // A place mods go (`"host": true`): Preferences gives
                        // each a section of the mods it holds.
                        "host": is_host(name),
                        // The mods it opens as surfaces (mod.json `opens`).
                        "opens": manifest(name).get("opens").and_then(|o| o.as_array()).map(|o| o.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default(),
                        // Drawn in mods' own windows (tiles): the title strip
                        // atop each, or a part of a stack.
                        "inTiles": name == "titlebar" || names.iter().any(|n| stack(n).is_some_and(|s| s.contains(name))),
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
        // Which mods each host of Managr's has embedded now (embed.rs,
        // publish_hosted): null when Managr isn't running.
        .function("hostedMods", |_| {
            thread_local! {
                static READ: std::cell::RefCell<Option<(std::time::Instant, Option<serde_json::Value>)>> = const { std::cell::RefCell::new(None) };
            }
            if let Some(v) = READ.with_borrow(|r| r.as_ref().filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)).map(|(_, v)| v.clone())) {
                return Ok(v.map(|v| json_to_host(&v)).unwrap_or(HostValue::Null));
            }
            let v = crate::embed::read_hosted();
            READ.with_borrow_mut(|r| *r = Some((std::time::Instant::now(), v.clone())));
            Ok(v.map(|v| json_to_host(&v)).unwrap_or(HostValue::Null))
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
            // A first install is the opt-in to the AI loop, so shots go on
            // too; an update leaves them as you set them.
            let home = crate::install::home();
            let first = crate::install::agent_loop_installed(&home).is_none();
            let done = crate::install::install_skill(&home, replace).and_then(|()| if first { crate::shot::set_allowed(true) } else { Ok(()) });
            Ok(done.err().map_or(HostValue::Null, HostValue::Str))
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
            let home = crate::install::home();
            let first = crate::install::agent_loop_installed(&home).is_none();
            let done = crate::install::program()
                .and_then(|program| crate::install::install_link(&home, &program, replace))
                .and_then(|()| if first { crate::shot::set_allowed(true) } else { Ok(()) });
            Ok(done.err().map_or(HostValue::Null, HostValue::Str))
        })
        // `managr shot` on or off (decision 0047): only here, never through
        // setSetting.
        .function("shotsAllowed", |_| Ok(HostValue::Bool(crate::shot::allowed())))
        .function("setShotsAllowed", |a| {
            let on = a.boolean(0)?;
            Ok(crate::shot::set_allowed(on).err().map_or(HostValue::Null, HostValue::Str))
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
        // One mod's page: its settings' schema, their values (defaults
        // filled in), and what it declares it uses, with why.
        .function("modDetail", |a| {
            let name = a.string(0)?;
            plain_name(name).map_err(HostError::new)?;
            let mut schema = manifest(name).get("settings").and_then(|x| x.as_object()).cloned().unwrap_or_default();
            // Settings that need a provider that isn't on aren't offered.
            schema.retain(|_, field| super::super::document::shown_without_provider(field, |k| provider(k).is_some()));
            let values = crate::settings::values(name, &serde_json::Value::Object(schema.clone()));
            let caps: Vec<serde_json::Value> = capability_reasons(name).into_iter().map(|(c, why)| serde_json::json!({ "name": c, "why": why })).collect();
            Ok(json_to_host(&serde_json::json!({ "schema": schema, "values": values, "capabilities": caps })))
        })
        // One of a mod's settings from its page's controls: only what its
        // schema declares, of the kind it declares (lists and objects go
        // through the editor). Null clears it. Null back, or what's wrong.
        .function("setModSetting", |a| {
            let (name, key) = (a.string(0)?.to_owned(), a.string(1)?.to_owned());
            let value = host_to_json(a.value(2)?);
            plain_name(&name).map_err(HostError::new)?;
            let schema = manifest(&name).get("settings").cloned().unwrap_or_default();
            if let Err(why) = setting_fits(&schema, &key, &value) {
                return Ok(HostValue::Str(why));
            }
            Ok(crate::settings::try_set(&name, &key, value).err().map_or(HostValue::Null, HostValue::Str))
        })
        // Show Log for a mod that needs a look: its `.error` (yours), else
        // Managr's log.
        .function("showModLog", |a| {
            let name = a.string(0)?;
            plain_name(name).map_err(HostError::new)?;
            let file = user_dir().join(format!("{name}.error"));
            if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
                let _ = std::process::Command::new("open").arg("-t").arg(&file).spawn();
            } else {
                let _ = std::process::Command::new("open").args(["-a", "Console", MANAGR_LOG]).spawn();
            }
            Ok(HostValue::Null)
        })
        // Themes (Preferences › Theme).
        .function("themes", |_| Ok(json_to_host(&themes_now())))
        .function("setTheme", |a| {
            let name = a.string(0)?;
            if !crate::theme::valid_name(name) {
                return Ok(HostValue::Str(format!("{name:?} isn't a theme's name")));
            }
            // Managr's own is the default: the setting goes.
            let value = if name == crate::theme::DEFAULT_NAME { serde_json::Value::Null } else { name.into() };
            Ok(crate::settings::try_set("managr", "theme", value).err().map_or(HostValue::Null, HostValue::Str))
        })
        // Copies the theme in use to a new file in themes/ and picks it.
        .function("duplicateTheme", |_| {
            let picked = crate::settings::get("managr", "theme").and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| crate::theme::DEFAULT_NAME.into());
            let answer = match crate::theme::duplicate(&crate::paths::themes_dir(), &picked) {
                Ok(copy) => match crate::settings::try_set("managr", "theme", copy.clone().into()) {
                    Ok(()) => serde_json::json!({ "name": copy }),
                    Err(e) => serde_json::json!({ "name": copy, "error": e }),
                },
                Err(e) => serde_json::json!({ "error": e }),
            };
            Ok(json_to_host(&answer))
        })
        .function("revealThemes", |_| {
            let dir = crate::paths::themes_dir();
            let at = if dir.is_dir() { dir } else { crate::paths::config() };
            let _ = std::process::Command::new("open").arg(&at).spawn();
            Ok(HostValue::Null)
        })
        // Permissions › Reset…: clears what macOS remembers about Managr's
        // own permissions (permissions::reset_managr), after Preferences
        // asked you. Null, or what failed.
        .function("resetPermissions", |_| Ok(crate::permissions::reset_managr().err().map_or(HostValue::Null, HostValue::Str)))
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

/// Where Managr's log goes when it's started as CLAUDE.md says (and as a
/// tile app starts it): what Show Log opens when a mod has no `.error`.
const MANAGR_LOG: &str = "/tmp/managr.log";

/// What stopped a mod, for Needs a look: its `.error` (a mod of yours that
/// failed to load or draw), else its mod.json's first problem.
fn mod_problem(name: &str) -> Option<String> {
    if is_yours(name) {
        let file = user_dir().join(format!("{name}.error"));
        if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file())
            && let Ok(text) = std::fs::read_to_string(&file)
            && let Some(line) = text.lines().map(str::trim).find(|l| !l.is_empty())
        {
            return Some(line.to_string());
        }
    }
    problems(&manifest(name), is_yours(name)).into_iter().next()
}

/// Whether `value` may be written as setting `key` of a mod whose settings
/// schema is `schema`: declared, of its kind (lists and objects only through
/// the editor), a choice one of its options, a number in its range. Null
/// (clear it) always fits a declared setting.
pub(super) fn setting_fits(schema: &serde_json::Value, key: &str, value: &serde_json::Value) -> Result<(), String> {
    use serde_json::Value;
    let field = schema.get(key).ok_or_else(|| format!("{key:?} isn't one of this mod's settings"))?;
    if value.is_null() {
        return Ok(());
    }
    let kind = field.get("type").and_then(Value::as_str).unwrap_or_default();
    let ok = match kind {
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "choice" => field.get("options").and_then(Value::as_array).is_some_and(|o| o.contains(value)),
        "number" => value.as_f64().is_some_and(|n| {
            n.is_finite() && field.get("min").and_then(Value::as_f64).is_none_or(|m| n >= m) && field.get("max").and_then(Value::as_f64).is_none_or(|m| n <= m)
        }),
        _ => return Err(format!("{key} is a {kind}: change it in the editor below")),
    };
    if ok { Ok(()) } else { Err(format!("{value} doesn't fit {key}")) }
}

/// Every theme for Preferences › Theme: its name, what it says it is,
/// where it is, whether it's the one picked, and its colours light and
/// dark (for swatches and the contrast check), or why it can't be used.
fn themes_now() -> serde_json::Value {
    let picked = crate::settings::get("managr", "theme").and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| crate::theme::DEFAULT_NAME.into());
    themes_json(&crate::theme::listing(&crate::paths::themes_dir()), &picked)
}

/// themes_now for a listing and the picked name.
pub(super) fn themes_json(list: &[crate::theme::Listed], picked: &str) -> serde_json::Value {
    let colours = |t: &crate::theme::Theme, dark: bool| {
        let all = crate::theme::for_mods(t, dark);
        let only: serde_json::Map<String, serde_json::Value> =
            all.as_object().into_iter().flatten().filter(|(_, v)| v.as_str().is_some_and(|s| s.starts_with('#'))).map(|(k, v)| (k.clone(), v.clone())).collect();
        serde_json::Value::Object(only)
    };
    serde_json::Value::Array(
        list.iter()
            .map(|l| {
                let mut o = serde_json::json!({
                    "name": l.name, "description": l.description, "file": l.file, "builtIn": l.file.is_none(),
                    "current": l.name == picked, "error": l.theme.as_ref().err(),
                });
                if let Ok(t) = &l.theme {
                    o["light"] = colours(t, false);
                    o["dark"] = colours(t, true);
                }
                o
            })
            .collect(),
    )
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
        Err(why) => {
            // Where Managr runs from, when that's why (MAN-17).
            let placement = crate::pin::app_bundle().and_then(|b| crate::install::placement(&b).key());
            serde_json::json!({ "state": "unavailable", "path": path, "why": why, "placement": placement, "onPath": on, "rcFile": rc, "line": line })
        }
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
    // Mods you added that declare something but have no helper yet (or
    // use only what Managr answers itself, such as window titles or
    // signals): what they declare, and why (decision 0043).
    for name in names().into_iter().filter(|n| !is_trusted(n)) {
        let caps = capability_reasons(&name);
        if caps.is_empty() || helpers.iter().any(|h| h["mod"] == name.as_str()) {
            continue;
        }
        helpers.push(serde_json::json!({
            "app": null, "mod": name, "title": title(&name).unwrap_or_else(|| name.clone()),
            "capabilities": caps.into_iter().map(|(c, why)| serde_json::json!({ "name": c, "why": why })).collect::<Vec<_>>(),
            "running": false, "permissions": [],
        }));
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
    fn a_mods_page_writes_only_settings_its_schema_declares_of_their_kind() {
        let schema = serde_json::json!({
            "on": { "type": "boolean", "default": false, "title": "On" },
            "n": { "type": "number", "default": 5, "min": 1, "max": 10, "title": "N" },
            "side": { "type": "choice", "options": ["left", "right"], "default": "left", "title": "Side" },
            "name": { "type": "string", "default": "", "title": "Name" },
            "list": { "type": "list", "default": [], "title": "List" },
        });
        for (k, v) in [("on", serde_json::json!(true)), ("n", 3.into()), ("side", "right".into()), ("name", "x".into()), ("n", serde_json::Value::Null), ("list", serde_json::Value::Null)] {
            assert!(setting_fits(&schema, k, &v).is_ok(), "{k} {v}");
        }
        for (k, v) in [("on", serde_json::json!("yes")), ("n", 0.into()), ("n", 11.into()), ("n", "3".into()), ("side", "top".into()), ("list", serde_json::json!(["a"])), ("nope", true.into())] {
            assert!(setting_fits(&schema, k, &v).is_err(), "{k} {v}");
        }
    }

    #[test]
    fn themes_for_preferences_carry_their_colours_and_which_is_picked() {
        let list = crate::theme::listing(std::path::Path::new("/nonexistent"));
        let json = themes_json(&list, "loud");
        let all = json.as_array().unwrap();
        assert_eq!(all[0]["name"], "managr");
        assert_eq!(all[0]["current"], false);
        assert_eq!(all[1]["current"], true);
        assert_eq!(all[1]["light"]["surface"], "#ff00ffff");
        assert!(all[0]["dark"]["fg"].as_str().unwrap().starts_with('#'));
        // Only colours: no sizes or names.
        assert!(all[0]["light"].get("type").is_none() && all[0]["light"].get("name").is_none());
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
