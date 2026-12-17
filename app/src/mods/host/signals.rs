//! The signal bus.

use super::*;

pub(super) fn register(m: HostModule) -> HostModule {
    m
        .function("signals", |_| Ok(json_to_host(&serde_json::Value::Array(crate::bus::live()))))
        .function("openSignal", |a| {
            crate::bus::act(a.string(0)?, a.string(1)?);
            Ok(HostValue::Null)
        })
        .function("dismissSignal", |a| {
            crate::bus::send(&serde_json::json!({ "op": "dismiss", "source": a.string(0)?, "id": a.string(1)? }));
            Ok(HostValue::Null)
        })
}
