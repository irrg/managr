//! The window layer: Rift running inside marmot's process (irrg/rift, marmot
//! branch), read through its own client the same way its CLI does.

use std::time::Duration;

use rift_client::{EventKind, RiftCommand, RiftMachClient, WorkspaceData};

/// Starts Rift on GPUI's main loop. Spaces start unmanaged: Rift watches
/// windows but moves nothing until a space is activated.
pub fn start() -> Result<(), String> {
    let mtm = objc2::MainThreadMarker::new().ok_or("not on the main thread")?;
    // marmot's own Rift config, so a standalone Rift's config stays separate.
    let config = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/marmot/rift.toml"));
    rift_wm::embed::start(mtm, rift_wm::embed::Options { config, stack_line: false, ..Default::default() })
}

/// Workspaces with their windows, re-sent after every Rift event.
pub fn watch() -> async_channel::Receiver<Result<Vec<WorkspaceData>, String>> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::spawn(move || {
        // Rift's server comes up a moment after start().
        std::thread::sleep(Duration::from_millis(500));
        loop {
            let client = match RiftMachClient::connect() {
                Ok(c) if c.is_available() => c,
                _ => {
                    if tx.send_blocking(Err("waiting for the window engine".into())).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            };
            let sub = match client.subscribe(EventKind::All) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send_blocking(Err(format!("cannot follow the window engine: {e:?}")));
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            };
            loop {
                let list = client.get_workspaces(None).map_err(|e| format!("{e:?}"));
                if tx.send_blocking(list).is_err() {
                    return;
                }
                if sub.recv_event().is_err() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    rx
}

/// Runs a Rift command off the UI thread.
pub fn command(cmd: RiftCommand) {
    std::thread::spawn(move || {
        let result = RiftMachClient::connect().and_then(|c| c.execute(cmd));
        if let Err(e) = result {
            eprintln!("marmot: rift command failed: {e:?}");
        }
    });
}
