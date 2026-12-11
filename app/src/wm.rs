//! The window layer: Rift running inside Sidestep's process (irrg/rift, Sidestep
//! branch), read through its own client the same way its CLI does.

use std::time::Duration;

use rift_client::{EventKind, RiftCommand, RiftMachClient, WorkspaceData};

/// Starts Rift on GPUI's main loop. Spaces start unmanaged: Rift watches
/// windows but moves nothing until a space is activated.
pub fn start() -> Result<(), String> {
    let mtm = objc2::MainThreadMarker::new().ok_or("not on the main thread")?;
    // Sidestep's own Rift config, so a standalone Rift's config stays separate.
    let config = Some(crate::spaces::rift_config());
    rift_wm::embed::start(mtm, rift_wm::embed::Options {
        config,
        stack_line: false,
        // Manage from the start if ⌥Z was on when Sidestep last ran.
        default_disable: !managed_last_time(),
        ..Default::default()
    })
}

/// Whether Rift was managing windows (⌥Z on) when Sidestep last ran.
pub fn managed_last_time() -> bool {
    crate::state::get_bool("managed").unwrap_or(false)
}

/// Remembers ⌥Z, from Rift's per-display `is_active_space`.
struct ManagedMemory {
    saved: bool,
    seen_managed: bool,
}

impl ManagedMemory {
    fn new() -> Self {
        ManagedMemory { saved: managed_last_time(), seen_managed: false }
    }

    fn observe(&mut self, managed: bool) {
        self.seen_managed |= managed;
        // Right after launch Rift reports nothing managed while it starts, so
        // "off" only counts once it has been seen on in this run.
        if managed == self.saved || (!managed && !self.seen_managed) {
            return;
        }
        self.saved = managed;
        crate::state::set_bool("managed", managed);
    }
}

/// What Rift shows: workspaces with their windows.
pub struct Snapshot {
    pub workspaces: Vec<WorkspaceData>,
}

/// A snapshot, re-sent after every Rift event.
pub fn watch() -> async_channel::Receiver<Result<Snapshot, String>> {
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
                let list = client.get_workspaces(None).map_err(|e| format!("{e:?}")).map(|workspaces| Snapshot { workspaces });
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
/// Runs commands in order on one thread.
pub fn commands(cmds: Vec<RiftCommand>) {
    std::thread::spawn(move || {
        let Ok(client) = RiftMachClient::connect() else { return };
        for cmd in cmds {
            if let Err(e) = client.execute(cmd) {
                eprintln!("sidestep: rift command failed: {e:?}");
            }
        }
    });
}

pub fn command(cmd: RiftCommand) {
    std::thread::spawn(move || {
        let result = RiftMachClient::connect().and_then(|c| c.execute(cmd));
        if let Err(e) = result {
            eprintln!("sidestep: rift command failed: {e:?}");
        }
    });
}

/// Saves ⌥Z whenever it changes. Rift sends no event for it, so this checks
/// every 2 seconds on a thread of its own (one small query; nothing redraws).
pub fn remember_managed() {
    std::thread::spawn(|| {
        let mut memory = ManagedMemory::new();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let Ok(client) = RiftMachClient::connect() else { continue };
            if let Ok(displays) = client.get_displays() {
                memory.observe(displays.iter().any(|d| d.is_active_space));
            }
        }
    });
}
