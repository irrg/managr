//! Providers: a mod that declares `"provides": "spaces"` in its mod.json
//! gives the rest what spaces mean. Its facts are what it shares
//! (`spaces.current`, which only it may share); its verbs arrive as
//! requests: a consumer calls `request("spaces", verb, args)`, and the
//! switched-on provider takes each from `nextRequest()`. With no provider
//! on, a request is refused and `provider("spaces")` is null: the rail is a
//! Dock.
//!
//! No provider ships with Managr 0.1 (0029): this is the hook for one you
//! add, such as a Rift mod talking to a Rift you run yourself.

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
