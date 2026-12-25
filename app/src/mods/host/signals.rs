//! The signal bus. A mod you add needs the `signals` capability for all
//! three: signals say what wants you, and opening one runs its action (a
//! command, say).

use super::*;

pub(super) fn register(m: HostModule, caller: crate::privileged::Caller) -> HostModule {
    let (c1, c2, c3) = (caller.clone(), caller.clone(), caller);
    m
        .function("signals", move |_| {
            gate(&c1, "signals")?;
            Ok(json_to_host(&serde_json::Value::Array(crate::bus::live())))
        })
        .function("openSignal", move |a| {
            gate(&c2, "openSignal")?;
            crate::bus::act(a.string(0)?, a.string(1)?);
            Ok(HostValue::Null)
        })
        .function("dismissSignal", move |a| {
            gate(&c3, "dismissSignal")?;
            crate::bus::send(&serde_json::json!({ "op": "dismiss", "source": a.string(0)?, "id": a.string(1)? }));
            Ok(HostValue::Null)
        })
}
