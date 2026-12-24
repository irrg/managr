//! Setup (setup.rs): window access as setup and the gear show it, setup's
//! record, and opening the card. Asking macOS, saving the record and the
//! Dock's edge are only the setup mod's.

use super::*;

/// Window access now, for setup and the gear: its status, the System
/// Settings page by this macOS's name for it, whether it's added by hand
/// (27.3 and later: the steps; before, one switch), and the page's link.
fn window_access() -> serde_json::Value {
    use crate::permissions as p;
    serde_json::json!({
        "status": p::accessibility().key(),
        "page": p::accessibility_page(),
        "byHand": p::accessibility_by_hand(),
        "url": p::accessibility_url(),
    })
}

pub(super) fn register(m: HostModule, name: String) -> HostModule {
    m.function("windowAccess", |_| Ok(json_to_host(&window_access())))
        .function("setupState", |_| Ok(json_to_host(&crate::setup::record())))
        .function("openSetup", move |a| {
            let step = a.string(0).ok().map(String::from);
            if crate::broker::in_managr() {
                request(Request::Setup(step));
            } else {
                // In a tile: Managr opens it, asked over its socket (it
                // answers only Preferences'), off this thread.
                let name = name.clone();
                std::thread::spawn(move || {
                    let ask = serde_json::json!({ "op": "openSetup", "step": step });
                    if let Err(e) = crate::broker::call_managr(&name, ask, Some(std::time::Duration::from_secs(2))) {
                        eprintln!("managr: can't open setup: {e}");
                    }
                });
            }
            Ok(HostValue::Null)
        })
}

/// What only the setup mod may call.
pub(super) fn register_own(m: HostModule) -> HostModule {
    m.function("askWindowAccess", |_| {
        crate::permissions::ask_accessibility();
        Ok(HostValue::Null)
    })
    .function("saveSetupState", |a| {
        crate::setup::save(&host_to_json(a.value(0)?)).map_err(HostError::new)?;
        Ok(HostValue::Null)
    })
    .function("dockEdge", |_| Ok(HostValue::Str(crate::setup::dock_edge().into())))
}
