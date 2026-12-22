//! Providers: a mod that declares `"provides": "spaces"` in its mod.json
//! gives the rest what spaces mean. Its facts are what it shares
//! (`spaces.current`, which only it may share); its verbs arrive as
//! requests: a consumer calls `request("spaces", verb, args)`, and the
//! switched-on provider takes each from `nextRequest()`. With no provider
//! on, a request is refused and `provider("spaces")` is null: the rail is a
//! Dock.
//!
//! The embedded window engine's own calls (`spaces()`, `switchSpace()`…)
//! are the built-in provider's alone: registered only for a built-in mod
//! that provides spaces, and refused at call time unless it's the
//! provider then.

use super::*;

/// How many requests wait for a provider before more are refused.
const QUEUE: usize = 32;
/// A request older than this when the provider takes it is dropped: a click
/// from a while ago shouldn't switch spaces now.
const STALE_MS: f64 = 2000.;

thread_local! {
    /// Requests waiting for each provider, by its name.
    static QUEUES: std::cell::RefCell<std::collections::HashMap<String, (async_channel::Sender<serde_json::Value>, async_channel::Receiver<serde_json::Value>)>> = Default::default();
}

fn queue(provider: &str) -> (async_channel::Sender<serde_json::Value>, async_channel::Receiver<serde_json::Value>) {
    QUEUES.with_borrow_mut(|q| q.entry(provider.to_string()).or_insert_with(|| async_channel::bounded(QUEUE)).clone())
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_millis() as f64)
}

/// Hands a request to the switched-on provider of `kind`: its name, or why
/// not.
pub fn send(from: &str, kind: &str, verb: &str, args: serde_json::Value) -> Result<String, String> {
    if !KINDS.contains(&kind) {
        return Err(format!("nothing provides {kind:?} (kinds: {})", KINDS.join(", ")));
    }
    let Some(to) = provider(kind) else { return Err(format!("no {kind} provider is on")) };
    let message = serde_json::json!({ "verb": verb, "args": args, "from": from, "at": now_ms() });
    queue(&to).0.try_send(message).map_err(|_| format!("the {kind} provider ({to}) isn't taking requests"))?;
    Ok(to)
}

/// Whether a request taken now is still worth doing.
fn fresh(message: &serde_json::Value, now: f64) -> bool {
    message.get("at").and_then(|a| a.as_f64()).is_some_and(|at| now - at <= STALE_MS)
}

/// Whether `name` may use the embedded engine's calls now: built in (not
/// your copy) and the switched-on spaces provider.
fn engine_allowed(name: &str) -> Result<(), HostError> {
    if is_trusted(name) && provider("spaces").as_deref() == Some(name) {
        Ok(())
    } else {
        Err(HostError::new(format!("{name} isn't the built-in spaces provider: only it drives the window engine")))
    }
}

/// Whether a mod gets the engine's calls at all (decided at load).
pub(super) fn gets_engine(name: &str, trusted: bool) -> bool {
    trusted && provides(name).as_deref() == Some("spaces")
}

pub(super) fn register(m: HostModule, name: String) -> HostModule {
    m.function("provider", |a| Ok(provider(a.string(0)?).map(HostValue::Str).unwrap_or(HostValue::Null)))
        .function("request", {
            let name = name.clone();
            move |a| {
                let kind = a.string(0)?.to_owned();
                let verb = a.string(1)?.to_owned();
                let args = a.get(2).map(host_to_json).unwrap_or(serde_json::Value::Null);
                send(&name, &kind, &verb, args).map(HostValue::Str).map_err(HostError::new)
            }
        })
        .async_function("nextRequest", move |_| {
            let Some(kind) = provides(&name) else {
                return Err(HostError::new(format!("{name} provides nothing: add \"provides\" to its mod.json")));
            };
            let rx = queue(&name).1;
            let me = name.clone();
            Ok(async move {
                loop {
                    let message = rx.recv().await.map_err(|_| HostError::new("Managr is shutting down"))?;
                    // Still the provider, and asked recently: else dropped.
                    if provider(&kind).as_deref() == Some(me.as_str()) && fresh(&message, now_ms()) {
                        return Ok(json_to_host(&message));
                    }
                }
            })
        })
}

/// The embedded engine's calls, for the built-in spaces provider only.
pub(super) fn register_engine(m: HostModule, name: String) -> HostModule {
    let n = name.clone();
    let m = m.function("spaces", move |_| {
        engine_allowed(&n)?;
        Ok(match crate::wm::latest() {
            Some(list) => json_to_host(&serde_json::to_value(list).unwrap_or_default()),
            None => HostValue::Null,
        })
    });
    let n = name.clone();
    let m = m.function("managed", move |_| {
        engine_allowed(&n)?;
        Ok(HostValue::Bool(crate::wm::managed_now()))
    });
    let n = name.clone();
    let m = m.function("setManaged", move |a| {
        engine_allowed(&n)?;
        crate::wm::set_managed(a.boolean(0)?);
        Ok(HostValue::Null)
    });
    let n = name.clone();
    let m = m.function("switchSpace", move |a| {
        engine_allowed(&n)?;
        let index = a.number(0)? as usize;
        crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::SwitchToWorkspace(index)));
        Ok(HostValue::Null)
    });
    let n = name.clone();
    let m = m.function("moveWindowToSpace", move |a| {
        engine_allowed(&n)?;
        let (server_id, index) = (a.number(0)? as u32, a.number(1)? as usize);
        crate::wm::command(rift_client::RiftCommand::Layout(rift_client::LayoutCommand::MoveWindowToWorkspace {
            workspace: rift_client::WorkspaceSelector::Index(index),
            follow: false,
            window_id: Some(server_id),
        }));
        Ok(HostValue::Null)
    });
    let n = name;
    m.function("focusWindow", move |a| {
        engine_allowed(&n)?;
        // A window from spaces(): its id ({pid, idx}) and server id.
        let w = a.value(0)?;
        let id = w.get("id").ok_or_else(|| HostError::new("focusWindow needs a window from spaces()"))?;
        let num = |k: &str| id.get(k).and_then(|v| v.as_number()).ok_or_else(|| HostError::new(format!("the window's id needs {k}")));
        let window_id = rift_client::WindowId { pid: num("pid")? as i32, idx: num("idx")? as u32 };
        let window_server_id = w.get("window_server_id").and_then(|v| v.as_number()).map(|v| v as u32);
        crate::wm::command(rift_client::RiftCommand::Reactor(rift_client::ReactorCommand::FocusWindow { window_id, window_server_id }));
        Ok(HostValue::Null)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_go_stale() {
        let now = 10_000.;
        assert!(fresh(&serde_json::json!({ "at": now - 100. }), now));
        assert!(!fresh(&serde_json::json!({ "at": now - STALE_MS - 1. }), now));
        assert!(!fresh(&serde_json::json!({}), now));
    }

    #[test]
    fn unknown_kinds_are_refused() {
        assert!(send("rail", "weather", "switch", serde_json::Value::Null).unwrap_err().contains("nothing provides"));
    }

    #[test]
    fn a_full_queue_refuses() {
        let (tx, _rx) = queue("test-provider");
        for _ in 0..QUEUE {
            tx.try_send(serde_json::Value::Null).unwrap();
        }
        assert!(tx.try_send(serde_json::Value::Null).is_err());
    }
}
