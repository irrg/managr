//! The window layer: Rift running inside Managr's process (irrg/rift, managr
//! branch), read through its own client the same way its CLI does.

use std::time::Duration;

use rift_client::{EventKind, RiftCommand, RiftMachClient, WorkspaceData};

/// Starts Rift on GPUI's main loop. Spaces start unmanaged: Rift watches
/// windows but moves nothing until a space is activated.
pub fn start() -> Result<(), String> {
    let mtm = objc2::MainThreadMarker::new().ok_or("not on the main thread")?;
    // Managr's own Rift config, so a standalone Rift's config stays separate.
    let config = Some(crate::spaces::rift_config());
    rift_wm::embed::start(mtm, rift_wm::embed::Options {
        config,
        stack_line: false,
        // Manage from the start if ⌥Z was on when Managr last ran.
        default_disable: !managed_last_time(),
        ..Default::default()
    })
}

/// Whether Rift was managing windows (⌥Z on) when Managr last ran.
pub fn managed_last_time() -> bool {
    crate::state::get_bool("managed").unwrap_or(false)
}

/// Remembers ⌥Z, from Rift's per-display `is_active_space`.
///
/// Rift also reports everything unmanaged for a moment while it starts and
/// while it shuts down, so "off" is saved only once it has held for
/// [`OFF_HOLDS`] in a run where management was seen on. A quit never lasts
/// that long; a real ⌥Z does.
struct ManagedMemory {
    saved: bool,
    seen_managed: bool,
    off_since: Option<std::time::Instant>,
}

const OFF_HOLDS: Duration = Duration::from_secs(2);

impl ManagedMemory {
    fn new() -> Self {
        ManagedMemory { saved: managed_last_time(), seen_managed: false, off_since: None }
    }

    /// What to save now, if anything, given what Rift reports at `now`.
    fn observe_at(&mut self, managed: bool, now: std::time::Instant) -> Option<bool> {
        self.seen_managed |= managed;
        if managed {
            self.off_since = None;
            if !self.saved {
                self.saved = true;
                return Some(true);
            }
            return None;
        }
        if !self.saved || !self.seen_managed {
            return None;
        }
        let since = *self.off_since.get_or_insert(now);
        if now.duration_since(since) >= OFF_HOLDS {
            self.saved = false;
            self.off_since = None;
            return Some(false);
        }
        None
    }

    fn observe(&mut self, managed: bool) {
        if let Some(value) = self.observe_at(managed, std::time::Instant::now()) {
            crate::state::set_bool("managed", value);
        }
    }
}

/// What Rift shows: workspaces with their windows.
pub struct Snapshot {
    pub workspaces: Vec<WorkspaceData>,
}

/// The latest spaces Rift reported, for mods (`spaces()`). None until the
/// window engine answers, or when it isn't running.
static LATEST: std::sync::Mutex<Option<Vec<WorkspaceData>>> = std::sync::Mutex::new(None);

pub fn latest() -> Option<Vec<WorkspaceData>> {
    LATEST.lock().unwrap().clone()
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
                if let Ok(snapshot) = &list {
                    *LATEST.lock().unwrap() = Some(snapshot.workspaces.clone());
                }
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
                eprintln!("managr: rift command failed: {e:?}");
            }
        }
    });
}

pub fn command(cmd: RiftCommand) {
    std::thread::spawn(move || {
        let result = RiftMachClient::connect().and_then(|c| c.execute(cmd));
        if let Err(e) = result {
            eprintln!("managr: rift command failed: {e:?}");
        }
    });
}

/// Whether Rift manages windows now (⌥Z), as last checked: for mods.
static MANAGED_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn managed_now() -> bool {
    MANAGED_NOW.load(std::sync::atomic::Ordering::Relaxed)
}

/// Turns managing windows on or off (what ⌥Z toggles), off the UI thread.
pub fn set_managed(on: bool) {
    std::thread::spawn(move || {
        let Ok(client) = RiftMachClient::connect() else { return };
        let now = client.get_displays().map(|d| d.iter().any(|d| d.is_active_space)).unwrap_or(false);
        if now != on {
            if let Err(e) = client.execute(RiftCommand::Reactor(rift_client::ReactorCommand::ToggleSpaceActivated)) {
                eprintln!("managr: rift command failed: {e:?}");
            } else {
                MANAGED_NOW.store(on, std::sync::atomic::Ordering::Relaxed);
            }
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
                let managed = displays.iter().any(|d| d.is_active_space);
                MANAGED_NOW.store(managed, std::sync::atomic::Ordering::Relaxed);
                memory.observe(managed);
            }
        }
    });
}

#[cfg(test)]
mod managed_tests {
    use super::*;
    use std::time::Instant;

    fn memory(saved: bool) -> ManagedMemory {
        ManagedMemory { saved, seen_managed: false, off_since: None }
    }

    #[test]
    fn a_quick_off_at_quit_is_not_saved() {
        let mut m = memory(true);
        let t = Instant::now();
        assert_eq!(m.observe_at(true, t), None);
        assert_eq!(m.observe_at(false, t + Duration::from_millis(100)), None);
        // The process ends here; nothing was saved.
    }

    #[test]
    fn a_lasting_off_is_saved_and_on_comes_back() {
        let mut m = memory(true);
        let t = Instant::now();
        m.observe_at(true, t);
        assert_eq!(m.observe_at(false, t + Duration::from_secs(1)), None);
        assert_eq!(m.observe_at(false, t + Duration::from_secs(4)), Some(false));
        assert_eq!(m.observe_at(true, t + Duration::from_secs(5)), Some(true));
    }

    #[test]
    fn off_while_starting_is_ignored() {
        let mut m = memory(true);
        let t = Instant::now();
        assert_eq!(m.observe_at(false, t), None);
        assert_eq!(m.observe_at(false, t + Duration::from_secs(10)), None);
    }
}
