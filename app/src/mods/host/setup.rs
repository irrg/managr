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

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let name = caller.name.clone();
    m.function("windowAccess", |_| Ok(json_to_host(&window_access())))
        .function("setupState", |_| Ok(json_to_host(&crate::setup::record())))
        // Only Managr's own mods (Preferences, its gear), as setup's other
        // verbs and Preferences' are, at a step setup has (MAN-39).
        .function("openSetup", move |a| {
            crate::privileged::trusted_only(&caller, "open setup").map_err(HostError::new)?;
            let step = match a.get(0) {
                None | Some(HostValue::Null) => None,
                Some(HostValue::Str(s)) if crate::setup::STEPS.contains(&s.as_str()) => Some(s.clone()),
                Some(other) => return Err(HostError::new(format!("openSetup: {other:?} isn't one of setup's steps ({})", crate::setup::STEPS.join(", ")))),
            };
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
