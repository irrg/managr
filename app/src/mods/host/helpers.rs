//! Calls macOS asks permission for: in Managr for a built-in mod, in the
//! mod's own helper app for yours (privileged.rs), once the mod has
//! declared the capability.

use super::*;

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let name = caller;
    m
        .async_function("appleScript", {
            let name = name.clone();
            move |a| {
            let source = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let got = crate::privileged::call(&who, serde_json::json!({ "op": "appleScript", "source": source }), None)
                    .map(|v| v.as_str().unwrap_or_default().to_string());
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let text = rx.recv().await.map_err(|_| HostError::new("the script was lost"))?.map_err(HostError::new)?;
                Ok(HostValue::from(text))
            })
        }})
        // A browser's tabs, through Apple Events (asks for Automation the
        // first time); null for an app that isn't a browser Managr knows.
        .async_function("tabs", {
            let name = name.clone();
            move |a| {
            let bundle = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                // Not a browser Managr knows: no need to start a helper.
                let got = if crate::tabs::is_browser(&bundle) { crate::privileged::call(&who, serde_json::json!({ "op": "tabs", "bundle": bundle }), None) } else { Ok(serde_json::Value::Null) };
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let got = rx.recv().await.map_err(|_| HostError::new("the tab read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&got))
            })
        }})
        .function("focusTab", {
            let name = name.clone();
            move |a| {
            let bundle = a.string(0)?.to_owned();
            let t = a.value(1)?;
            let n = |k: &str| t.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("focusTab needs a tab with {k}")));
            let request = serde_json::json!({ "op": "focusTab", "bundle": bundle, "window": n("window")?, "index": n("index")? });
            let who = name.clone();
            std::thread::spawn(move || {
                if let Err(e) = crate::privileged::call(&who, request, None) {
                    eprintln!("managr: {} cannot show the tab: {e}", who.name);
                }
            });
            Ok(HostValue::Null)
        }})
        .async_function("windowImage", {
            let name = name.clone();
            move |a| {
            let (id, max_width) = (a.number(0)? as u32, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                // Taken by the mod's helper, kept here for the mod to draw.
                let got = crate::privileged::call(&who, serde_json::json!({ "op": "windowImage", "id": id, "maxWidth": max_width }), None).and_then(|v| {
                    let file = std::path::PathBuf::from(v.as_str().unwrap_or_default());
                    let png = std::fs::read(&file).map_err(|e| e.to_string());
                    let _ = std::fs::remove_file(&file);
                    crate::capture::keep(id, png?)
                });
                let _ = tx.send_blocking(got);
            });
            Ok(async move {
                let shot = rx.recv().await.map_err(|_| HostError::new("the capture was lost"))?.map_err(HostError::new)?;
                Ok(HostObject::new()
                    .field("path", shot.path)
                    .field("width", shot.width as f64)
                    .field("height", shot.height as f64)
                    .into())
            })
        }})
        .async_function("events", {
            let name = name.clone();
            move |a| {
            let (from, to) = (a.number(0)?, a.number(1)?);
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::privileged::call(&who, serde_json::json!({ "op": "events", "from": from, "to": to }), None));
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the calendar read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&list))
            })
        }})
        // The Wi-Fi network's name, or null. macOS asks for Location the
        // first time (Managr's for a built-in mod, the helper's for yours).
        .async_function("wifiName", {
            let name = name.clone();
            move |_| {
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let _ = tx.send_blocking(crate::privileged::call(&who, serde_json::json!({ "op": "wifiName" }), None));
            });
            Ok(async move {
                let got = rx.recv().await.map_err(|_| HostError::new("the Wi-Fi read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&got))
            })
        }})
        // The Wi-Fi link's details and its addresses, or null when Wi-Fi
        // isn't joined. Read in Managr (macOS guards none of it) for any mod
        // that declares "network". The name only for a built-in mod that
        // declares "location" too, once Location is allowed: this never asks.
        .async_function("wifiInfo", {
            let who = name.clone();
            move |_| {
                let declared = network_allowed(&who, "wifiInfo")?;
                let with_name = crate::privileged::gets_wifi_name(crate::privileged::is_trusted_now(&who), &declared);
                let (tx, rx) = async_channel::bounded(1);
                std::thread::spawn(move || {
                    let _ = tx.send_blocking(wifi_info(with_name));
                });
                Ok(async move {
                    let got = rx.recv().await.map_err(|_| HostError::new("the Wi-Fi read was lost"))?;
                    Ok(json_to_host(&got))
                })
            }
        })
        // Bytes a second up and down on the primary interface, from its
        // counters: the difference since the last call (kept in Rust).
        .function("networkRates", {
            let who = name.clone();
            move |_| {
                network_allowed(&who, "networkRates")?;
                Ok(json_to_host(&match crate::network::rates() {
                    Some((interface, rates)) => serde_json::json!({
                        "interface": interface,
                        "up": rates.map(|r| r.0),
                        "down": rates.map(|r| r.1),
                    }),
                    None => serde_json::Value::Null,
                }))
            }
        })
        // The menu bar's items (macOS 27), in the mod's helper, which needs
        // Accessibility. Before macOS 27 the list is empty and no helper starts.
        .async_function("menuBarItems", menu_bar_call(name.clone(), |_| Ok(serde_json::json!({ "op": "menuBarItems" }))))
        // How far what's drawn in the menu bar's items reaches.
        .async_function("menuBarDrawn", menu_bar_call(name.clone(), |_| Ok(serde_json::json!({ "op": "menuBarDrawn" }))))
        .async_function("pressItem", menu_bar_call(name.clone(), |a| Ok(serde_json::json!({ "op": "pressItem", "id": a.string(0)? }))))
        .async_function("itemMenu", menu_bar_call(name.clone(), |a| Ok(serde_json::json!({ "op": "itemMenu", "id": a.string(0)? }))))
        // A line in Managr's log (stderr), under the mod's name: one line,
        // cut to LOG_CHARS, and at most LOG_LINES a minute per mod.
        .function("log", {
            let who = name.clone();
            move |a| {
                let text = a.string(0)?;
                if log_allowed(&who.name, std::time::Instant::now()) {
                    eprintln!("managr: {}: {}", who.name, log_line(text));
                }
                Ok(HostValue::Null)
            }
        })
        // The front app's menus in the menu bar: where they end.
        .async_function("appMenus", menu_bar_call(name.clone(), |_| Ok(serde_json::json!({ "op": "appMenus" }))))
        // What Managr hides in the menu bar for the band, and why not.
        // Only for a trusted mod that declares menuBarHiding.
        .function("menuBarHiding", {
            let who = name.clone();
            move |_| {
                let declared = crate::privileged::declared(true, &crate::mods::capabilities_with_why_in(&who.dir));
                let allowed = crate::privileged::is_trusted_now(&who) && crate::privileged::check(&who.name, &declared, &serde_json::json!({ "op": "menuBarHiding" })).is_ok();
                let status = if allowed { crate::menubar_hide::status() } else { serde_json::json!({ "hidden": [], "error": format!("{} can't see what Managr hides (built-in mods that declare \"menuBarHiding\" only)", who.name) }) };
                Ok(json_to_host(&status))
            }
        })
        // Restarts an app whose menu bar item hides only after a restart:
        // only apps on menuBarHiding()'s restart list, for the same mods.
        .async_function("restartApp", {
            let who = name.clone();
            move |a| {
                let bundle = a.string(0)?.to_string();
                let declared = crate::privileged::declared(true, &crate::mods::capabilities_with_why_in(&who.dir));
                let allowed = crate::privileged::is_trusted_now(&who) && crate::privileged::check(&who.name, &declared, &serde_json::json!({ "op": "menuBarHiding" })).is_ok();
                let (tx, rx) = async_channel::bounded(1);
                std::thread::spawn(move || {
                    let got = if allowed { crate::menubar_hide::restart_app(&bundle) } else { Err("only built-in mods that declare \"menuBarHiding\" can restart apps".into()) };
                    let _ = tx.send_blocking(got);
                });
                Ok(async move {
                    rx.recv().await.map_err(|_| HostError::new("the restart was lost"))?.map_err(HostError::new)?;
                    Ok(true.into())
                })
            }
        })
        .async_function("runMenuEntry", menu_bar_call(name.clone(), |a| Ok(serde_json::json!({ "op": "runMenuEntry", "id": a.string(0)?, "path": host_to_json(a.value(1)?) }))))
}

/// The most a mod's log() line keeps, in characters.
const LOG_CHARS: usize = 300;
/// How many lines a mod may log a minute; the rest are dropped.
const LOG_LINES: u32 = 10;

/// A mod's log() text as one line: control characters (new lines among
/// them) as spaces, cut to LOG_CHARS.
fn log_line(text: &str) -> String {
    let mut out: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(LOG_CHARS).collect();
    if text.chars().count() > LOG_CHARS {
        out.push('…');
    }
    out
}

thread_local! {
    /// Per mod: when its minute began and how many lines it has logged in it.
    static LOGGED: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, u32)>> = Default::default();
}

/// Whether `name` may log another line at `now` (LOG_LINES a minute).
fn log_allowed(name: &str, now: std::time::Instant) -> bool {
    LOGGED.with_borrow_mut(|m| {
        let e = m.entry(name.to_string()).or_insert((now, 0));
        if now.duration_since(e.0) >= std::time::Duration::from_secs(60) {
            *e = (now, 0);
        }
        e.1 += 1;
        e.1 <= LOG_LINES
    })
}

/// A menu bar call: the request built from the arguments, sent to the mod's
/// helper (or Managr) off the main thread. Before macOS 27, `[]` for the list and an
/// error for the rest, without starting a helper.
fn menu_bar_call(
    name: crate::privileged::Caller,
    build: impl Fn(&herdr_shell::host_modules::HostArguments) -> Result<serde_json::Value, HostError> + 'static,
) -> impl Fn(&herdr_shell::host_modules::HostArguments) -> Result<std::pin::Pin<Box<dyn std::future::Future<Output = herdr_shell::host_modules::HostResult> + Send>>, HostError> + 'static {
    move |a| {
        let request = build(a)?;
        let (tx, rx) = async_channel::bounded(1);
        let who = name.clone();
        std::thread::spawn(move || {
            let got = if crate::menubar_items::supported() {
                crate::privileged::call(&who, request, None)
            } else if request["op"] == "menuBarItems" {
                Ok(serde_json::json!([]))
            } else if request["op"] == "appMenus" || request["op"] == "menuBarDrawn" {
                Ok(serde_json::Value::Null)
            } else {
                Err("menu bar items can be used on macOS 27 and later".to_string())
            };
            let _ = tx.send_blocking(got);
        });
        Ok(Box::pin(async move {
            let got = rx.recv().await.map_err(|_| HostError::new("the menu bar call was lost"))?.map_err(HostError::new)?;
            Ok(json_to_host(&got))
        }))
    }
}

/// What the mod declares, if it may read network facts ("network"); yours
/// need a why, as for any capability.
fn network_allowed(who: &crate::privileged::Caller, op: &str) -> Result<Vec<String>, HostError> {
    let declared = crate::privileged::declared(crate::privileged::is_trusted_now(who), &crate::mods::capabilities_with_why_in(&who.dir));
    crate::privileged::check(&who.name, &declared, &serde_json::json!({ "op": op })).map_err(HostError::new)?;
    Ok(declared)
}

/// The Wi-Fi link as wifiInfo() answers it: CoreWLAN's details, the
/// interface's IPv4 address and its router; null when not joined.
fn wifi_info(with_name: bool) -> serde_json::Value {
    let Some(link) = crate::wifi::link(with_name) else { return serde_json::Value::Null };
    let routes = crate::network::routes();
    let router = crate::network::index_of(&link.interface).and_then(|i| crate::network::router_of(&routes, i));
    serde_json::json!({
        "ssid": link.ssid,
        "rssi": link.rssi,
        "noise": link.noise,
        "channel": link.channel,
        "band": link.band,
        "width": link.width,
        "txRate": link.tx_rate,
        "security": link.security,
        "interface": link.interface,
        "ip": crate::network::ipv4_of(&link.interface).map(|a| a.to_string()),
        "router": router.map(|a| a.to_string()),
    })
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn a_log_line_is_one_short_line() {
        assert_eq!(log_line("a\nb\tc"), "a b c");
        let long = "x".repeat(LOG_CHARS + 50);
        let got = log_line(&long);
        assert_eq!(got.chars().count(), LOG_CHARS + 1);
        assert!(got.ends_with('…'));
    }

    #[test]
    fn a_mod_logs_a_few_lines_a_minute() {
        let t = std::time::Instant::now();
        let n = (0..LOG_LINES + 5).filter(|_| log_allowed("chatty-test", t)).count();
        assert_eq!(n, LOG_LINES as usize);
        assert!(log_allowed("other-test", t));
        assert!(log_allowed("chatty-test", t + std::time::Duration::from_secs(61)));
    }
}
