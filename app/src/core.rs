//! A JSON-RPC connection to herdr-core through `hc connect` (stdin/stdout).
//! Calls block the calling thread; run them off the UI thread.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use serde_json::{Value, json};

type Pending = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, RpcError>>>>>;

#[derive(Debug, Clone)]
pub struct RpcError {
    pub message: String,
    #[allow(dead_code)] // part of herdr-core's error shape
    pub kind: Option<String>,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub struct Core {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Pending,
    next_id: AtomicU64,
}

impl Core {
    /// Connects. `on_notify` hears every message without an id (events,
    /// heartbeats, `missed`) on the reader thread.
    pub fn connect(on_notify: impl Fn(Value) + Send + 'static) -> Result<Arc<Core>> {
        let hc = hc_path();
        let mut child = Command::new(&hc)
            .arg("connect")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("cannot start `{hc} connect`; is herdr-core installed?"))?;
        let stdin = child.stdin.take().context("no stdin")?;
        let stdout = child.stdout.take().context("no stdout")?;
        let pending: Pending = Arc::default();
        let reader_pending = pending.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
                let id = msg.get("id").and_then(Value::as_u64);
                let waiter = id.and_then(|id| reader_pending.lock().unwrap().remove(&id));
                match waiter {
                    Some(tx) => {
                        let result = match msg.get("error") {
                            Some(e) => Err(RpcError {
                                message: e["message"].as_str().unwrap_or("error").to_string(),
                                kind: e["data"]["kind"].as_str().map(str::to_string),
                            }),
                            None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                        };
                        let _ = tx.send(result);
                    }
                    None => on_notify(msg),
                }
            }
            // Connection gone: fail everyone still waiting.
            for (_, tx) in reader_pending.lock().unwrap().drain() {
                let _ = tx.send(Err(RpcError { message: "herdr-core connection closed".into(), kind: None }));
            }
        });
        Ok(Arc::new(Core { child: Mutex::new(child), stdin: Mutex::new(stdin), pending, next_id: AtomicU64::new(1) }))
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        {
            let mut stdin = self.stdin.lock().unwrap();
            if writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_err() {
                self.pending.lock().unwrap().remove(&id);
                return Err(RpcError { message: "herdr-core connection closed".into(), kind: None });
            }
        }
        rx.recv().map_err(|_| RpcError { message: "herdr-core connection closed".into(), kind: None })?
    }

}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.child.lock().unwrap().kill();
    }
}

/// Where `hc` is: `SIDESTEP_HC`, else herdr's install in ~/.local/bin, else
/// the PATH (apps opened from Finder get a short one).
pub fn hc_path() -> String {
    if let Ok(hc) = std::env::var("SIDESTEP_HC") {
        return hc;
    }
    let local = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/hc");
    if local.is_file() { local.to_string_lossy().into_owned() } else { "hc".into() }
}
