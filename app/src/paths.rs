//! Where Managr's files are (decision 0034). Each path is defined here once.
//!
//! - **Yours**, in `~/.config/managr/`: `settings.json`, `state.json`,
//!   `signals.json`, `mods/` (your mods), `themes/` (your themes), the guide (`AGENTS.md`,
//!   `CLAUDE.md`, `gpui-kit.d.ts`, `managr.d.ts`, rewritten on every start),
//!   your own `AGENTS.local.md`, which Managr never writes, and `storage/`
//!   (what mods save, Managr's to write).
//! - **Plumbing**, in `~/Library/Application Support/Managr/`: helper apps
//!   (`brokers/`, `Tiles/`), the stamps of launchable mods' apps (`Apps/`;
//!   the apps themselves are in `~/Applications/Managr`, launchable.rs), the
//!   bus socket, locks and caches.
//!
//! `~/.config/managr` may itself be a link (a dotfile manager's): it's
//! resolved once, and the real folder is the root. Below the root Managr
//! never writes through a link: a linked `mods/` or `storage/` is read but
//! not written to (`real_dir`).
//!
//! Before 0034 your mods and their storage were in Application Support:
//! `move_to_config` moves them over once, on start.

use std::path::{Path, PathBuf};

/// The person's home folder. In unit tests, an empty folder of this test
/// run's own instead: tests run in parallel, while the Managr you use
/// reads and writes your real folder (settings.json, state.json, your mods
/// and themes, storage), so a test that reached it could see a change
/// land between two reads, or write into your folder. Tests that need a
/// home of their own pass one to the `_in` functions.
pub fn home() -> PathBuf {
    #[cfg(test)]
    return test_home();
    #[cfg(not(test))]
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// The unit tests' home: made once per run, empty, never your own.
#[cfg(test)]
fn test_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("managr-test-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).expect("the tests' home");
        h.canonicalize().unwrap_or(h)
    })
    .clone()
}

/// `~/.config/managr` as written, before any link is resolved.
pub fn config_unresolved_in(home: &Path) -> PathBuf {
    home.join(".config/managr")
}

/// The real folder `~/.config/managr` is: itself, or where a link at it
/// (or at `~/.config`) leads. Before it exists, its resolved parent's
/// `managr`.
pub fn config_in(home: &Path) -> PathBuf {
    let plain = config_unresolved_in(home);
    if let Ok(real) = plain.canonicalize() {
        return real;
    }
    plain.parent().and_then(|p| p.canonicalize().ok()).map(|p| p.join("managr")).unwrap_or(plain)
}

/// Your folder: `~/.config/managr`, resolved (config_in). Remembered once
/// it exists, for this process and this HOME.
pub fn config() -> PathBuf {
    static ROOT: std::sync::Mutex<Option<(PathBuf, PathBuf)>> = std::sync::Mutex::new(None);
    let home = home();
    let mut root = ROOT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((h, r)) = root.as_ref()
        && *h == home
    {
        return r.clone();
    }
    let resolved = config_in(&home);
    if resolved.is_dir() {
        *root = Some((home, resolved.clone()));
    }
    resolved
}

/// Your mods: `~/.config/managr/mods/`.
pub fn mods_dir() -> PathBuf {
    config().join("mods")
}

/// Your themes: `~/.config/managr/themes/<name>.json` (theme.rs). Read
/// through a link; `.error` files are never written through one.
pub fn themes_dir() -> PathBuf {
    config().join("themes")
}

/// What mods save (herdr's storage, one file per loaded copy):
/// `~/.config/managr/storage/`, Managr's to write.
pub fn storage_dir() -> PathBuf {
    config().join("storage")
}

/// Managr's plumbing: `~/Library/Application Support/Managr/`.
pub fn support_in(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Managr")
}

pub fn support() -> PathBuf {
    support_in(&home())
}

/// Whether `path` is in your folder (`~/.config/managr`, as written or
/// resolved), after resolving links in `path`. Nothing there is built in,
/// and no Managr.app there is Managr's.
pub fn in_config(path: &Path) -> bool {
    in_config_of(&home(), path)
}

pub fn in_config_of(home: &Path, path: &Path) -> bool {
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let roots = [config_in(home), config_unresolved_in(home)];
    roots.iter().any(|r| real.starts_with(r) || path.starts_with(r))
}

/// Whether `path` is in Application Support's Managr folder (helper apps),
/// after resolving links.
pub fn in_support(path: &Path) -> bool {
    let support = support();
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    real.starts_with(support.canonicalize().unwrap_or_else(|_| support.clone())) || path.starts_with(&support)
}

/// Ok when `dir` is a real folder (not a link, not a file); made first if
/// it's missing (only its last part: the folder above must be there).
/// Where Managr writes below your folder.
pub fn real_dir(dir: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.file_type().is_symlink() => Err(format!("{} is a link: Managr doesn't write through links", dir.display())),
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err(format!("{} isn't a folder", dir.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = dir.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("cannot make {}: {e}", parent.display()))?;
            }
            match std::fs::create_dir(dir) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => real_dir_now(dir),
                Err(e) => Err(format!("cannot make {}: {e}", dir.display())),
            }
        }
        Err(e) => Err(format!("cannot look at {}: {e}", dir.display())),
    }
}

/// real_dir without making it.
fn real_dir_now(dir: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() => Ok(()),
        _ => Err(format!("{} isn't a real folder", dir.display())),
    }
}

/// The storage folder for writing: real_dir(storage_dir()), with its
/// README; else, so a mod still loads, a folder of this run's in the
/// temporary folder (said once in the log).
pub fn storage_for_writes() -> PathBuf {
    let dir = storage_dir();
    match real_dir(&dir) {
        Ok(()) => {
            static MARKED: std::sync::Once = std::sync::Once::new();
            MARKED.call_once(|| {
                if !dir.join(STORAGE_README).exists() {
                    let _ = crate::mods::write_in(&dir, STORAGE_README, STORAGE_NOTE);
                }
            });
            dir
        }
        Err(e) => {
            static SAID: std::sync::Once = std::sync::Once::new();
            let temp = std::env::temp_dir().join(format!("managr-storage-{}", std::process::id()));
            SAID.call_once(|| eprintln!("managr: {e}; mods' storage goes to {} until it's a real folder", temp.display()));
            let _ = std::fs::create_dir_all(&temp);
            temp
        }
    }
}

/// The note in the storage folder saying whose it is.
pub const STORAGE_README: &str = "README.md";
const STORAGE_NOTE: &str = "# Managr's storage\n\nWhat mods save, one file per mod (Managr writes these). Don't edit or move them while Managr runs: \
it overwrites them. To forget what a mod saved, quit Managr and delete its file.\n";

/// The guide's files, which Managr writes into your folder on every start
/// (`CLAUDE.md` only when it's Managr's, marked).
pub const GUIDE_FILES: &[&str] = &["AGENTS.md", "gpui-kit.d.ts", "managr.d.ts"];

/// What the one-time move did, for the log and tests.
#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    /// Mod folders moved (by name).
    pub mods: Vec<String>,
    /// Storage files moved.
    pub storage: Vec<String>,
    /// Your other files moved to your folder (`AGENTS.local.md`).
    pub files: Vec<String>,
    /// Managr's old files removed from the old mods folder.
    pub removed: Vec<String>,
    /// What's left in the old mods folder, if it's still there.
    pub left: Vec<String>,
    /// Lines for the log: warnings and refusals.
    pub notes: Vec<String>,
}

/// Moves your mods and their storage from Application Support (before
/// 0034) into your folder, once. Safe to run on every start:
///
/// - Mod folders move only when the new `mods/` has none; when both have
///   some, nothing moves and the new one is used (a note says so). Storage
///   files the same way.
/// - Only real folders and files move (rename, never copy); a link is never
///   followed or moved, only noted. A move that fails (another disk) is
///   noted and left.
/// - From the old mods folder, Managr's own files go (the guide, a
///   `CLAUDE.md` with Managr's mark, `.error` files); your `AGENTS.local.md`
///   moves to your folder if there's none there. Anything else stays, and
///   so does the folder; an empty one goes.
pub fn move_to_config(home: &Path) -> Moved {
    let mut out = Moved::default();
    let (old_root, new_root) = (support_in(home), config_in(home));
    let (old_mods, new_mods) = (old_root.join("mods"), new_root.join("mods"));
    match std::fs::symlink_metadata(&old_mods) {
        Ok(m) if m.file_type().is_symlink() => out.notes.push(format!("{} is a link: left alone, nothing moved from it", old_mods.display())),
        Ok(m) if m.is_dir() => move_mods(&old_mods, &new_root, &new_mods, &mut out),
        _ => {}
    }
    let (old_store, new_store) = (old_root.join("storage"), new_root.join("storage"));
    match std::fs::symlink_metadata(&old_store) {
        Ok(m) if m.file_type().is_symlink() => out.notes.push(format!("{} is a link: left alone, nothing moved from it", old_store.display())),
        Ok(m) if m.is_dir() => move_storage(&old_store, &new_store, &mut out),
        _ => {}
    }
    out
}

/// Entries of `dir` as (name, metadata without following links), sorted.
fn entries(dir: &Path) -> Vec<(String, std::fs::Metadata)> {
    let mut list: Vec<(String, std::fs::Metadata)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.to_string(), std::fs::symlink_metadata(e.path()).ok()?)))
        .collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    list
}

fn move_mods(old: &Path, new_root: &Path, new: &Path, out: &mut Moved) {
    let old_list = entries(old);
    // A mod folder: a real folder, not hidden (Finder's and editors' are).
    let is_mod = |(n, m): &(String, std::fs::Metadata)| m.is_dir() && !n.starts_with('.');
    let mods: Vec<String> = old_list.iter().filter(|e| is_mod(e)).map(|(n, _)| n.clone()).collect();
    for (n, m) in &old_list {
        if m.file_type().is_symlink() && !n.starts_with('.') {
            out.notes.push(format!("{} is a link: not moved", old.join(n).display()));
        }
    }
    if !mods.is_empty() {
        let theirs = std::fs::symlink_metadata(new).ok();
        let new_has = entries(new).iter().any(|(n, m)| !n.starts_with('.') && (m.is_dir() || m.file_type().is_symlink()));
        if theirs.as_ref().is_some_and(|m| m.file_type().is_symlink()) {
            out.notes.push(format!("{} is a link: your mods stay in {}", new.display(), old.display()));
        } else if new_has && !resuming(new) {
            out.notes.push(format!("both {} and {} have mods: nothing moved, Managr uses {}", old.display(), new.display(), new.display()));
        } else if let Err(e) = real_dir(new) {
            out.notes.push(format!("{e}: your mods stay in {}", old.display()));
        } else {
            let moved = move_entries(old, new, mods, &mut out.notes);
            out.mods.extend(moved);
        }
    }
    // Managr's own files there, once no mod of yours is left beside them.
    let left_mods = entries(old).iter().any(|(n, m)| m.is_dir() && !n.starts_with('.'));
    if !left_mods {
        for (name, m) in entries(old) {
            if !m.file_type().is_file() {
                continue;
            }
            let path = old.join(&name);
            let managrs = GUIDE_FILES.contains(&name.as_str())
                || (name == "CLAUDE.md" && claude_md_is_managrs(&path))
                || (name.ends_with(".error") && name.len() > ".error".len());
            if managrs {
                match std::fs::remove_file(&path) {
                    Ok(()) => out.removed.push(name),
                    Err(e) => out.notes.push(format!("cannot remove {}: {e}", path.display())),
                }
            } else if name == "AGENTS.local.md" {
                let to = new_root.join(&name);
                if std::fs::symlink_metadata(&to).is_ok() {
                    out.notes.push(format!("{} stays: there's one in {} already", path.display(), new_root.display()));
                } else if real_dir(new_root).is_ok() {
                    match std::fs::rename(&path, &to) {
                        Ok(()) => out.files.push(name),
                        Err(e) => out.notes.push(format!("cannot move {}: {e}", path.display())),
                    }
                }
            }
        }
    }
    // An empty folder goes; else it stays, with what's left said.
    if std::fs::remove_dir(old).is_err() {
        out.left = entries(old).into_iter().map(|(n, _)| n).collect();
    }
}

/// Left in a folder while Managr moves things into it, and removed once
/// all have moved: a move cut short (a crash, a failed rename) goes on at
/// the next start, though the folder isn't empty.
const MOVING: &str = ".managr-moving";

/// Whether a move into `new` was cut short (its marker, a plain file).
fn resuming(new: &Path) -> bool {
    std::fs::symlink_metadata(new.join(MOVING)).is_ok_and(|m| m.file_type().is_file())
}

/// Renames each of `names` from `old` into `new` (a real folder), never
/// over anything there; returns those moved. The marker stays while any
/// failed, so the next start tries them again.
fn move_entries(old: &Path, new: &Path, names: Vec<String>, notes: &mut Vec<String>) -> Vec<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let marker = new.join(MOVING);
    let marked = std::fs::OpenOptions::new().write(true).create(true).truncate(true).custom_flags(libc::O_NOFOLLOW).open(&marker);
    if let Err(e) = marked {
        notes.push(format!("cannot mark {}: {e}; nothing moved", new.display()));
        return Vec::new();
    }
    let (mut moved, mut all) = (Vec::new(), true);
    for name in names {
        let (from, to) = (old.join(&name), new.join(&name));
        // rename(2) never follows a link; `to` is checked fresh.
        if std::fs::symlink_metadata(&to).is_ok() {
            notes.push(format!("{} is there already: {name} not moved", to.display()));
            continue;
        }
        match std::fs::rename(&from, &to) {
            Ok(()) => moved.push(name),
            Err(e) => {
                all = false;
                notes.push(format!("cannot move {} to {}: {e}", from.display(), to.display()));
            }
        }
    }
    if all {
        let _ = std::fs::remove_file(&marker);
    }
    moved
}

/// Whether a CLAUDE.md is Managr's: a plain file with Managr's mark first.
fn claude_md_is_managrs(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
        && std::fs::read_to_string(path).is_ok_and(|t| t.lines().next() == Some(crate::mods::CLAUDE_MARK))
}

fn move_storage(old: &Path, new: &Path, out: &mut Moved) {
    let files: Vec<String> = entries(old).into_iter().filter(|(n, m)| m.file_type().is_file() && !n.starts_with('.')).map(|(n, _)| n).collect();
    for (n, m) in entries(old) {
        if m.file_type().is_symlink() {
            out.notes.push(format!("{} is a link: not moved", old.join(n).display()));
        }
    }
    if !files.is_empty() {
        let new_has = entries(new).iter().any(|(n, _)| !n.starts_with('.') && n != STORAGE_README);
        if std::fs::symlink_metadata(new).is_ok_and(|m| m.file_type().is_symlink()) {
            out.notes.push(format!("{} is a link: mods' storage stays in {}", new.display(), old.display()));
        } else if new_has && !resuming(new) {
            out.notes.push(format!("both {} and {} have storage: nothing moved, Managr uses {}", old.display(), new.display(), new.display()));
        } else if let Err(e) = real_dir(new) {
            out.notes.push(format!("{e}: mods' storage stays in {}", old.display()));
        } else {
            let moved = move_entries(old, new, files, &mut out.notes);
            out.storage.extend(moved);
        }
    }
    let _ = std::fs::remove_dir(old);
}

/// The move, on Managr's start, said in the log.
pub fn move_to_config_now() {
    let home = home();
    let m = move_to_config(&home);
    let (old, new) = (support_in(&home), config_in(&home));
    let mut did = Vec::new();
    if !m.mods.is_empty() {
        did.push(format!("moved mods {}", m.mods.join(", ")));
    }
    if !m.files.is_empty() {
        did.push(format!("moved {}", m.files.join(", ")));
    }
    if !m.storage.is_empty() {
        did.push(format!("moved {} storage file(s)", m.storage.len()));
    }
    if !m.removed.is_empty() {
        did.push(format!("removed Managr's old {}", m.removed.join(", ")));
    }
    if !did.is_empty() {
        eprintln!("managr: from {} to {} (decision 0034): {}", old.display(), new.display(), did.join("; "));
    }
    for note in &m.notes {
        eprintln!("managr: moving to {}: {note}", new.display());
    }
    // Said once, on the start that moved things: what's left stays put.
    if !m.left.is_empty() && !did.is_empty() {
        eprintln!("managr: {} stays, with what isn't Managr's: {}", old.join("mods").display(), m.left.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// A temp home, fresh.
    fn home(tag: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("managr-paths-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        h.canonicalize().unwrap()
    }

    fn old_mods(h: &Path) -> PathBuf {
        support_in(h).join("mods")
    }

    fn a_mod(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(dir.join(name).join("mod.json"), format!("{{\"title\":\"{name}\"}}")).unwrap();
    }

    fn guide_in(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        for f in GUIDE_FILES {
            std::fs::write(dir.join(f), "managr's").unwrap();
        }
        std::fs::write(dir.join("CLAUDE.md"), format!("{}\nRead AGENTS.md\n", crate::mods::CLAUDE_MARK)).unwrap();
    }

    #[test]
    fn paths_resolve_under_home() {
        let h = home("resolve");
        assert_eq!(config_in(&h), h.join(".config/managr"));
        assert_eq!(support_in(&h), h.join("Library/Application Support/Managr"));
        std::fs::create_dir_all(h.join(".config/managr")).unwrap();
        assert_eq!(config_in(&h), h.join(".config/managr"));
        assert!(in_config_of(&h, &h.join(".config/managr/mods/clock")));
        assert!(!in_config_of(&h, &support_in(&h).join("mods/clock")));
        assert!(!in_config_of(&h, &h.join(".config/managr-other")));
    }

    #[test]
    fn a_linked_config_folder_is_the_real_folder() {
        let h = home("linked-root");
        let dotfiles = h.join("dotfiles/managr");
        std::fs::create_dir_all(&dotfiles).unwrap();
        std::fs::create_dir_all(h.join(".config")).unwrap();
        symlink(&dotfiles, h.join(".config/managr")).unwrap();
        assert_eq!(config_in(&h), dotfiles);
        // Both spellings are your folder.
        assert!(in_config_of(&h, &dotfiles.join("mods/x")));
        assert!(in_config_of(&h, &h.join(".config/managr/mods/x")));
        // Writes inside it work: the move lands in the real folder.
        a_mod(&old_mods(&h), "clock");
        let m = move_to_config(&h);
        assert_eq!(m.mods, vec!["clock".to_string()], "{m:?}");
        assert!(dotfiles.join("mods/clock/mod.json").is_file());
        assert!(std::fs::symlink_metadata(h.join(".config/managr")).unwrap().file_type().is_symlink());
        // A linked ~/.config, too.
        let h2 = home("linked-dotconfig");
        std::fs::create_dir_all(h2.join("dots/config")).unwrap();
        symlink(h2.join("dots/config"), h2.join(".config")).unwrap();
        assert_eq!(config_in(&h2), h2.join("dots/config/managr"));
    }

    #[test]
    fn old_mods_only_move_and_managrs_files_go() {
        let h = home("old-only");
        let old = old_mods(&h);
        guide_in(&old);
        a_mod(&old, "clock");
        a_mod(&old, "world-clock");
        std::fs::write(old.join("clock.error"), "boom\n").unwrap();
        std::fs::write(old.join("AGENTS.local.md"), "my notes\n").unwrap();
        std::fs::create_dir_all(support_in(&h).join("storage")).unwrap();
        std::fs::write(support_in(&h).join("storage/surface-2-clock.json"), "{}").unwrap();
        std::fs::create_dir_all(support_in(&h).join("brokers")).unwrap();
        let m = move_to_config(&h);
        let new = config_in(&h);
        assert_eq!(m.mods, vec!["clock".to_string(), "world-clock".into()], "{m:?}");
        assert_eq!(m.files, vec!["AGENTS.local.md".to_string()]);
        assert_eq!(m.storage, vec!["surface-2-clock.json".to_string()]);
        assert!(new.join("mods/clock/mod.json").is_file() && new.join("mods/world-clock/mod.json").is_file());
        assert_eq!(std::fs::read_to_string(new.join("AGENTS.local.md")).unwrap(), "my notes\n");
        assert!(new.join("storage/surface-2-clock.json").is_file());
        // The old folders are gone; plumbing stays.
        assert!(!old.exists() && !support_in(&h).join("storage").exists(), "{m:?}");
        assert!(support_in(&h).join("brokers").is_dir());
        assert!(m.notes.is_empty(), "{m:?}");
        // Again: nothing to do.
        assert_eq!(move_to_config(&h), Moved::default());
    }

    #[test]
    fn with_mods_in_both_nothing_moves() {
        let h = home("both");
        let old = old_mods(&h);
        guide_in(&old);
        a_mod(&old, "clock");
        a_mod(&config_in(&h).join("mods"), "weather");
        std::fs::create_dir_all(support_in(&h).join("storage")).unwrap();
        std::fs::write(support_in(&h).join("storage/a.json"), "old").unwrap();
        std::fs::create_dir_all(config_in(&h).join("storage")).unwrap();
        std::fs::write(config_in(&h).join("storage/b.json"), "new").unwrap();
        let m = move_to_config(&h);
        assert!(m.mods.is_empty() && m.storage.is_empty() && m.removed.is_empty(), "{m:?}");
        assert!(m.notes.iter().any(|n| n.contains("both") && n.contains("have mods")), "{m:?}");
        assert!(m.notes.iter().any(|n| n.contains("have storage")), "{m:?}");
        // Everything where it was, the guide included (a mod still sits beside it).
        assert!(old.join("clock/mod.json").is_file() && old.join("AGENTS.md").is_file());
        assert!(config_in(&h).join("mods/weather/mod.json").is_file());
        assert_eq!(std::fs::read_to_string(support_in(&h).join("storage/a.json")).unwrap(), "old");
        assert!(m.left.contains(&"clock".to_string()));
    }

    #[test]
    fn a_move_cut_short_goes_on_at_the_next_start() {
        let h = home("resume");
        let (old, new) = (old_mods(&h), config_in(&h).join("mods"));
        a_mod(&old, "clock");
        a_mod(&old, "weather");
        // As if Managr stopped after moving clock.
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join(MOVING), "").unwrap();
        std::fs::rename(old.join("clock"), new.join("clock")).unwrap();
        let m = move_to_config(&h);
        assert_eq!(m.mods, vec!["weather".to_string()], "{m:?}");
        assert!(new.join("weather/mod.json").is_file() && !new.join(MOVING).exists());
        assert!(!old.exists());
        // Without the marker, mods in both stay where they are.
        a_mod(&old, "timer");
        assert!(move_to_config(&h).mods.is_empty());
        assert!(old.join("timer/mod.json").is_file());
    }

    #[test]
    fn with_neither_nothing_happens() {
        let h = home("neither");
        assert_eq!(move_to_config(&h), Moved::default());
        assert!(!config_in(&h).exists(), "nothing made");
        // An old folder with only Managr's files: they go, and it does.
        guide_in(&old_mods(&h));
        let m = move_to_config(&h);
        assert!(m.mods.is_empty() && m.removed.len() == 4, "{m:?}");
        assert!(!old_mods(&h).exists());
    }

    #[test]
    fn links_are_never_followed_or_moved() {
        let h = home("links");
        let old = old_mods(&h);
        let elsewhere = h.join("elsewhere");
        a_mod(&elsewhere, "linked-mod");
        std::fs::write(elsewhere.join("AGENTS.md"), "not managr's to delete").unwrap();
        guide_in(&old);
        std::fs::remove_file(old.join("AGENTS.md")).unwrap();
        symlink(elsewhere.join("AGENTS.md"), old.join("AGENTS.md")).unwrap();
        symlink(elsewhere.join("linked-mod"), old.join("linked-mod")).unwrap();
        a_mod(&old, "clock");
        let m = move_to_config(&h);
        assert_eq!(m.mods, vec!["clock".to_string()], "{m:?}");
        assert!(m.notes.iter().any(|n| n.contains("linked-mod") && n.contains("link")), "{m:?}");
        // The link stays a link, where it was; its target untouched.
        assert!(std::fs::symlink_metadata(old.join("linked-mod")).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(old.join("AGENTS.md")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(elsewhere.join("AGENTS.md")).unwrap(), "not managr's to delete");
        assert!(elsewhere.join("linked-mod/mod.json").is_file());
        assert!(!config_in(&h).join("mods/linked-mod").exists());
        assert!(m.left.contains(&"linked-mod".to_string()) && m.left.contains(&"AGENTS.md".to_string()), "{m:?}");

        // A linked old mods folder: nothing moves out of it.
        let h2 = home("links-old");
        a_mod(&h2.join("there"), "clock");
        std::fs::create_dir_all(support_in(&h2)).unwrap();
        symlink(h2.join("there"), old_mods(&h2)).unwrap();
        let m = move_to_config(&h2);
        assert!(m.mods.is_empty() && m.notes.len() == 1, "{m:?}");
        assert!(h2.join("there/clock/mod.json").is_file());

        // A linked new mods folder: nothing moves into it.
        let h3 = home("links-new");
        a_mod(&old_mods(&h3), "clock");
        std::fs::create_dir_all(h3.join("target")).unwrap();
        std::fs::create_dir_all(config_in(&h3)).unwrap();
        symlink(h3.join("target"), config_in(&h3).join("mods")).unwrap();
        let m = move_to_config(&h3);
        assert!(m.mods.is_empty(), "{m:?}");
        assert_eq!(std::fs::read_dir(h3.join("target")).unwrap().count(), 0);
        assert!(old_mods(&h3).join("clock/mod.json").is_file());

        // A linked storage file stays.
        let h4 = home("links-storage");
        std::fs::create_dir_all(support_in(&h4).join("storage")).unwrap();
        std::fs::write(h4.join("secret.json"), "x").unwrap();
        symlink(h4.join("secret.json"), support_in(&h4).join("storage/a.json")).unwrap();
        let m = move_to_config(&h4);
        assert!(m.storage.is_empty() && !m.notes.is_empty(), "{m:?}");
        assert!(!config_in(&h4).join("storage/a.json").exists());
    }

    #[test]
    fn your_claude_md_and_other_files_stay() {
        let h = home("yours");
        let old = old_mods(&h);
        guide_in(&old);
        std::fs::write(old.join("CLAUDE.md"), "my own CLAUDE.md\n").unwrap();
        std::fs::write(old.join("notes.txt"), "mine").unwrap();
        a_mod(&old, "clock");
        let m = move_to_config(&h);
        assert_eq!(m.mods, vec!["clock".to_string()]);
        assert_eq!(std::fs::read_to_string(old.join("CLAUDE.md")).unwrap(), "my own CLAUDE.md\n");
        assert_eq!(std::fs::read_to_string(old.join("notes.txt")).unwrap(), "mine");
        assert!(!old.join("AGENTS.md").exists() && !old.join("managr.d.ts").exists());
        assert_eq!(m.left, vec!["CLAUDE.md".to_string(), "notes.txt".into()]);
        // Your AGENTS.local.md, when you have one in both: both stay.
        let h2 = home("local-both");
        std::fs::create_dir_all(old_mods(&h2)).unwrap();
        std::fs::write(old_mods(&h2).join("AGENTS.local.md"), "old").unwrap();
        std::fs::create_dir_all(config_in(&h2)).unwrap();
        std::fs::write(config_in(&h2).join("AGENTS.local.md"), "new").unwrap();
        let m = move_to_config(&h2);
        assert_eq!(std::fs::read_to_string(config_in(&h2).join("AGENTS.local.md")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(old_mods(&h2).join("AGENTS.local.md")).unwrap(), "old");
        assert_eq!(m.left, vec!["AGENTS.local.md".to_string()]);
    }

    #[test]
    fn real_dir_refuses_links_and_makes_missing_folders() {
        let h = home("real-dir");
        let d = h.join("a/b");
        real_dir(&d).unwrap();
        assert!(d.is_dir());
        real_dir(&d).unwrap();
        symlink(&d, h.join("link")).unwrap();
        assert!(real_dir(&h.join("link")).unwrap_err().contains("link"));
        std::fs::write(h.join("file"), "").unwrap();
        assert!(real_dir(&h.join("file")).is_err());
    }
}
