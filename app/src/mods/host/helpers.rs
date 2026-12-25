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
        // counters: the difference since this copy's last call (kept in
        // Rust, one reading per loaded copy of the mod).
        .function("networkRates", {
            let who = name.clone();
            let last = std::sync::Arc::new(std::sync::Mutex::new(None));
            move |_| {
                network_allowed(&who, "networkRates")?;
                Ok(json_to_host(&match crate::network::rates(&last) {
                    Some((interface, rates)) => serde_json::json!({
                        "interface": interface,
                        "up": rates.map(|r| r.0),
                        "down": rates.map(|r| r.1),
                    }),
                    None => serde_json::Value::Null,
                }))
            }
        })
        // The public IP address, or null: one request to Cloudflare, made
        // in Managr for a built-in mod and in its helper for yours, once
        // the mod declares "publicIP" (0033). Refused when it doesn't; null
        // when the request fails. The log says which, never the address.
        .async_function("publicIP", {
            let who = name.clone();
            move |_| {
                crate::privileged::refuse_capped(&who).map_err(HostError::new)?;
                let declared = crate::privileged::declared(crate::privileged::is_trusted_now(&who), &crate::mods::capabilities_with_why_in(&who.dir));
                crate::privileged::check(&who.name, &declared, &serde_json::json!({ "op": "publicIP" })).map_err(HostError::new)?;
                let (tx, rx) = async_channel::bounded(1);
                let who = who.clone();
                std::thread::spawn(move || {
                    // Over the timeout (5 s) and the time a helper takes to start.
                    let got = crate::privileged::call(&who, serde_json::json!({ "op": "publicIP" }), Some(std::time::Duration::from_secs(20)));
                    match &got {
                        Ok(_) => eprintln!("managr: {} asked for the public IP: answered", who.name),
                        Err(e) => eprintln!("managr: {} asked for the public IP: {e}", who.name),
                    }
                    let _ = tx.send_blocking(got.unwrap_or(serde_json::Value::Null));
                });
                Ok(async move {
                    let got = rx.recv().await.map_err(|_| HostError::new("the public IP request was lost"))?;
                    Ok(json_to_host(&got))
                })
            }
        })
}

/// What the mod declares, if it may read network facts ("network"); yours
/// need a why, as for any capability.
fn network_allowed(who: &crate::privileged::Caller, op: &str) -> Result<Vec<String>, HostError> {
    crate::privileged::refuse_capped(who).map_err(HostError::new)?;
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
