//! What runs in the mod's own helper app (broker.rs), so the
//! permission is the mod's, not Managr's.

use super::*;

pub(super) fn register(m: HostModule, name: String) -> HostModule {
    m
        // What macOS asks permission for runs in the mod's own helper app
        // (broker.rs), so the permission is the mod's, not Managr's.
        .async_function("appleScript", {
            let name = name.clone();
            move |a| {
            let source = a.string(0)?.to_owned();
            let (tx, rx) = async_channel::bounded(1);
            let who = name.clone();
            std::thread::spawn(move || {
                let got = crate::broker::call(&who, serde_json::json!({ "op": "appleScript", "source": source }))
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
                let got = if crate::tabs::is_browser(&bundle) { crate::broker::call(&who, serde_json::json!({ "op": "tabs", "bundle": bundle })) } else { Ok(serde_json::Value::Null) };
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
                if let Err(e) = crate::broker::call(&who, request) {
                    eprintln!("managr: {who} cannot show the tab: {e}");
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
                let got = crate::broker::call(&who, serde_json::json!({ "op": "windowImage", "id": id, "maxWidth": max_width })).and_then(|v| {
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
                let _ = tx.send_blocking(crate::broker::call(&who, serde_json::json!({ "op": "events", "from": from, "to": to })));
            });
            Ok(async move {
                let list = rx.recv().await.map_err(|_| HostError::new("the calendar read was lost"))?.map_err(HostError::new)?;
                Ok(json_to_host(&list))
            })
        }})
}
