//! Hot reload for your mods, watched by Managr rather than herdr-shell's
//! Watcher: the same polling (a quarter second, script sources only, a
//! burst of writes taken as one change), but the reload's outcome comes
//! back here, so a save that fails to compile writes the mod's `.error` and
//! the next good one clears it (herdr's watcher keeps the old view and only
//! logs, or puts a toast in a window that isn't its ShellRoot). Reloading is
//! herdr-shell's `reload_now`, which keeps the last good view on failure.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{App, Entity, Task, Window};
use herdr_shell::{ShellRoot, ShellRuntime};

const POLL: Duration = Duration::from_millis(250);
const DEBOUNCE: Duration = Duration::from_millis(200);
const MAX_DEPTH: usize = 8;
const MAX_FILES: usize = 4096;

/// What a scan sees of a mod's script sources: the newest change, how many
/// files and how many bytes (an add, a delete or an edit moves one).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Stamp {
    newest: Option<SystemTime>,
    files: usize,
    bytes: u64,
}

/// Scans `dir` for `.js` and `.mjs` files, skipping hidden entries, links,
/// `node_modules` and `target`, at most MAX_DEPTH deep and MAX_FILES files
/// (as herdr-shell's watcher does), and the mod's top-level `managr/`:
/// Managr writes that copy of `managr/ui` itself (folder.rs, place_ui), so
/// writing it is never an edit to reload for, as herdr's watcher passes
/// over the files herdr writes. A missing folder is an empty tree.
pub(super) fn scan(dir: &Path) -> Stamp {
    let mut stamp = Stamp::default();
    let mut pending = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                let managed = depth == 0 && name == super::UI_FOLDER;
                if depth < MAX_DEPTH && name != "node_modules" && name != "target" && !managed {
                    pending.push((entry.path(), depth + 1));
                }
                continue;
            }
            let source = name.rsplit_once('.').is_some_and(|(_, e)| e == "js" || e == "mjs");
            if !kind.is_file() || !source || stamp.files >= MAX_FILES {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            stamp.files += 1;
            stamp.bytes = stamp.bytes.saturating_add(meta.len());
            if let Ok(m) = meta.modified() {
                stamp.newest = Some(stamp.newest.map_or(m, |n| n.max(m)));
            }
        }
    }
    stamp
}

/// A mod's sources, and whether they've changed and then stayed still for
/// DEBOUNCE (an editor writes a file in several steps).
pub(super) struct Sources {
    dir: PathBuf,
    stamp: Stamp,
    changed_at: Option<Instant>,
}

impl Sources {
    pub(super) fn new(dir: PathBuf) -> Self {
        let stamp = scan(&dir);
        Sources { dir, stamp, changed_at: None }
    }

    /// True once per settled change, `now` being the time of this look.
    pub(super) fn settled(&mut self, now: Instant) -> bool {
        let stamp = scan(&self.dir);
        if stamp != self.stamp {
            self.stamp = stamp;
            self.changed_at = Some(now);
        }
        match self.changed_at {
            Some(at) if now.saturating_duration_since(at) >= DEBOUNCE => {
                self.changed_at = None;
                true
            }
            _ => false,
        }
    }
}

/// Reloads `root` (mod `name`, of yours, in `dir`) when its sources change,
/// writing or clearing its `.error` with the outcome. Stops when the task is
/// dropped, or when the root, runtime or window is gone.
pub(super) fn start(name: &str, dir: PathBuf, runtime: &Rc<ShellRuntime>, root: &Entity<ShellRoot>, window: &mut Window, cx: &mut App) -> Task<()> {
    let handle = window.window_handle();
    let runtime = Rc::downgrade(runtime);
    let root = root.downgrade();
    let name = name.to_string();
    let mut sources = Sources::new(dir.clone());
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(POLL).await;
            let (changed, back) = cx
                .background_executor()
                .spawn(async move {
                    let changed = sources.settled(Instant::now());
                    (changed, sources)
                })
                .await;
            sources = back;
            let (Some(runtime), Some(root)) = (runtime.upgrade(), root.upgrade()) else { break };
            if !changed {
                continue;
            }
            // An import of `managr/ui` added since it loaded needs the copy
            // before the reload.
            if let Err(e) = super::place_ui_if_yours(&dir) {
                eprintln!("managr: mod {name}: {e}");
            }
            let reached = handle.update(cx, |_, window, cx| match runtime.reload_now(&root, window, cx) {
                Ok(()) => {
                    eprintln!("managr: reloaded mod {name}");
                    super::report_error(&name, None);
                }
                Err(e) => {
                    let message = format!("{e:#}");
                    eprintln!("managr: mod {name} didn't reload (the last good version stays): {message}");
                    super::report_error(&name, Some(&message));
                }
            });
            if reached.is_err() {
                break;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_reported_once_it_settles() {
        let dir = std::env::temp_dir().join(format!("managr-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("main.js"), "a").unwrap();
        let mut s = Sources::new(dir.clone());
        let t = Instant::now();
        assert!(!s.settled(t));
        // Only script sources count.
        std::fs::write(dir.join("mod.json"), "{}").unwrap();
        std::fs::write(dir.join(".hidden.js"), "x").unwrap();
        assert!(!s.settled(t + Duration::from_secs(1)));
        // An edit: seen, then reported once it's been still for a while.
        std::fs::write(dir.join("lib/day.js"), "bb").unwrap();
        assert!(!s.settled(t + Duration::from_secs(2)));
        assert!(s.settled(t + Duration::from_secs(3)));
        assert!(!s.settled(t + Duration::from_secs(4)));
        // A write during the quiet period pushes it on.
        std::fs::write(dir.join("main.js"), "abc").unwrap();
        assert!(!s.settled(t + Duration::from_millis(5000)));
        std::fs::write(dir.join("main.js"), "abcd").unwrap();
        assert!(!s.settled(t + Duration::from_millis(5100)));
        assert!(!s.settled(t + Duration::from_millis(5250)));
        assert!(s.settled(t + Duration::from_millis(5400)));
        // Managr's copy of `managr/ui` isn't an edit (no reload loop), but
        // the same name deeper down is the mod's own.
        std::fs::create_dir_all(dir.join("managr")).unwrap();
        std::fs::write(dir.join("managr/ui.js"), "export {}").unwrap();
        assert!(!s.settled(t + Duration::from_millis(5500)));
        assert!(!s.settled(t + Duration::from_millis(5800)));
        std::fs::create_dir_all(dir.join("lib/managr")).unwrap();
        std::fs::write(dir.join("lib/managr/x.js"), "x").unwrap();
        assert!(!s.settled(t + Duration::from_millis(5850)));
        assert!(s.settled(t + Duration::from_millis(6100)));
        // The folder gone: an empty tree, one change.
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!s.settled(t + Duration::from_millis(6500)));
        assert!(s.settled(t + Duration::from_secs(7)));
        assert_eq!(scan(&dir), Stamp::default());
    }
}
