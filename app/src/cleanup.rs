//! Tidies Application Support on start: helper apps nothing uses now.
//!
//! - `brokers/`: helper apps made for built-in mods before decision 0021
//!   (built-ins use Managr's permissions since), with their stamps, build
//!   locks, sockets and locks. Only a helper whose id is a built-in's (now
//!   or before 0021) and that no mod of yours uses: a helper of a mod of
//!   yours you removed in Finder stays for Preferences › Permissions, which
//!   lists it as unused.
//! - `Tiles/`: tile apps for mods that no longer exist (yours or built in),
//!   with their stamps and build locks. Never one that's running.
//!
//! Only apps Managr made: a `.app` folder (not a link) whose Info.plist
//! has Managr's bundle id for it and runs `managr`, and, in `Tiles/`, whose
//! folder is named as Managr names it. Apps go to the Trash, never deleted
//! outright; sockets and locks (empty files) are removed. Every step is
//! logged. Nothing is done when your mods folder or the built-ins can't be
//! read.

use std::path::{Path, PathBuf};

/// The built-in mods there were up to decision 0021, when they still got
/// helpers of their own.
const BUILT_IN_BEFORE_0021: &[&str] = &[
    "app-menu", "apps", "calendar", "chrome", "desk", "drag-ghost", "managr-preferences", "menubar", "music", "onedrive-status", "popover",
    "popover-next", "preferences", "rail", "rail-next", "spaces", "tag", "titlebar", "trash", "wifi", "window", "windows",
];

const HELPER_PREFIX: &str = "dev.irrg.managr.mod.";

/// What to tidy: apps for the Trash, files to remove, and the helpers'
/// bundle ids to quit first.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub quit: Vec<String>,
    pub trash: Vec<PathBuf>,
    pub remove: Vec<PathBuf>,
}

/// A helper id or tile id, as broker.rs and tile.rs make them from a name.
fn helper_id(name: &str) -> String {
    name.replace('_', "-")
}

/// The bundle id of the app at `app`, if Managr made it: a real folder whose
/// Info.plist runs `managr` with an id that starts with `prefix`. The rest
/// of the id after the prefix.
fn made_by_managr(app: &Path, prefix: &str) -> Option<String> {
    std::fs::symlink_metadata(app).ok().filter(|m| m.is_dir())?;
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).ok()?;
    if crate::helper_app::plist_string(&plist, "CFBundleExecutable").as_deref() != Some("managr") {
        return None;
    }
    let id = crate::helper_app::plist_string(&plist, "CFBundleIdentifier")?;
    let rest = id.strip_prefix(prefix)?;
    let plain = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then(|| rest.to_string())
}

/// Whether `path` is a file (not a folder; a link counts as a file) that
/// isn't locked by anyone now.
fn free_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir()) && crate::pin::lock_file(path, false).is_some()
}

fn is_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir())
}

/// The plan for `support` (Application Support/Managr), with the names of
/// your mods (None: your mods folder can't be read) and the built-ins', and
/// whether an app with a bundle id is running.
pub fn plan_in(support: &Path, yours: Option<&[String]>, builtins: &[String], running: &dyn Fn(&str) -> bool) -> Plan {
    let mut plan = Plan::default();
    let Some(yours) = yours else { return plan };
    if builtins.is_empty() {
        return plan;
    }
    let yours_ids: Vec<String> = yours.iter().map(|n| helper_id(n).to_ascii_lowercase()).collect();
    let builtin_ids: Vec<String> = builtins.iter().map(|n| helper_id(n)).chain(BUILT_IN_BEFORE_0021.iter().map(|n| n.to_string())).collect();

    // brokers/: built-ins' old helpers.
    let brokers = support.join("brokers");
    let mut helper_apps: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(&brokers).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "app") {
            continue;
        }
        if let Some(id) = made_by_managr(&path, HELPER_PREFIX) {
            helper_apps.push((id, path));
        }
    }
    helper_apps.sort();
    let mut gone_ids = Vec::new();
    for (id, app) in &helper_apps {
        if yours_ids.contains(&id.to_ascii_lowercase()) || !builtin_ids.contains(id) {
            continue;
        }
        plan.quit.push(format!("{HELPER_PREFIX}{id}"));
        plan.trash.push(app.clone());
        for side in [app.with_extension("stamp"), app.with_extension("lock")] {
            if is_file(&side) {
                plan.remove.push(side);
            }
        }
        gone_ids.push(id.clone());
    }
    // Sockets and locks of helpers that are going, or whose app is gone and
    // that no mod of yours uses (a helper's notes left by an older Remove).
    let kept_ids: Vec<&String> = helper_apps.iter().map(|(id, _)| id).filter(|id| !gone_ids.contains(id)).collect();
    let mut notes = Vec::new();
    for entry in std::fs::read_dir(&brokers).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = [".sock", ".run.lock", ".start.lock"].iter().find_map(|e| file.strip_suffix(e)) else { continue };
        if id.is_empty() || id.starts_with('.') || kept_ids.iter().any(|k| *k == id) || yours_ids.iter().any(|y| y.eq_ignore_ascii_case(id)) {
            continue;
        }
        let path = entry.path();
        if !is_file(&path) {
            continue;
        }
        // A helper still holding its run lock is running: for the gone
        // ones, it's quit first, so their locks are taken as free.
        let run_lock = brokers.join(format!("{id}.run.lock"));
        if !gone_ids.iter().any(|g| g == id) && run_lock.exists() && !free_file(&run_lock) {
            continue;
        }
        notes.push(path);
    }
    // A build lock (`<app name>.lock`) for a helper app that's gone.
    for entry in std::fs::read_dir(&brokers).into_iter().flatten().flatten() {
        let path = entry.path();
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = file.strip_suffix(".lock") else { continue };
        if !stem.starts_with("Managr ") || stem.ends_with(".run") || stem.ends_with(".start") {
            continue;
        }
        let app = brokers.join(format!("{stem}.app"));
        if !app.exists() && !brokers.join(format!("{stem}.stamp")).exists() && free_file(&path) {
            notes.push(path);
        }
    }
    // Managr's socket from before it moved into `.managr/`.
    let old = brokers.join(".managr.sock");
    if std::fs::symlink_metadata(&old).is_ok_and(|m| {
        use std::os::unix::fs::FileTypeExt;
        m.file_type().is_socket()
    }) && std::os::unix::net::UnixStream::connect(&old).is_err()
    {
        notes.push(old);
    }
    notes.sort();
    notes.dedup();
    for n in notes {
        if !plan.remove.contains(&n) {
            plan.remove.push(n);
        }
    }

    // Tiles/: tiles of mods that are gone.
    let tiles = support.join("Tiles");
    let names: Vec<String> = yours.iter().chain(builtins).map(|n| crate::tile::tile_id(n)).collect();
    let mut tile_apps: Vec<PathBuf> = std::fs::read_dir(&tiles).into_iter().flatten().flatten().map(|e| e.path()).collect();
    tile_apps.sort();
    for app in tile_apps {
        let Some(stem) = app.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
        if app.extension().is_none_or(|e| e != "app") {
            continue;
        }
        let Some(tid) = made_by_managr(&app, crate::tile::TILE_PREFIX) else { continue };
        // Names and bundle ids ignore case; herdr's own mods' tiles
        // (`herdr:<name>`) aren't mod folders.
        let known = names.iter().any(|n| n.eq_ignore_ascii_case(&tid));
        if tid != stem || known || tid.starts_with("herdr-") || running(&format!("{}{tid}", crate::tile::TILE_PREFIX)) {
            continue;
        }
        plan.trash.push(app.clone());
        for side in [tiles.join(format!("{tid}.stamp")), tiles.join(format!("{tid}.lock"))] {
            if is_file(&side) {
                plan.remove.push(side);
            }
        }
    }
    plan
}

/// The names of the mod folders in `dir` (any folder, or link, not
/// hidden: one whose mod.json is broken, or a link to a disk that isn't
/// there, still counts), or None if `dir` can't be read. No `dir` at all
/// is no mods, but only when the folder it would be in is there (a linked
/// ~/.config/managr whose disk is gone is unreadable, not empty).
fn folder_names(dir: &Path) -> Option<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && std::fs::symlink_metadata(dir).is_err()
                && dir.parent().is_some_and(|p| std::fs::metadata(p).is_ok_and(|m| m.is_dir())) =>
        {
            return Some(Vec::new());
        }
        Err(_) => return None,
    };
    let mut out = Vec::new();
    for e in entries {
        let e = e.ok()?;
        let name = e.file_name().to_string_lossy().into_owned();
        let kind = std::fs::symlink_metadata(e.path()).ok()?.file_type();
        if !name.starts_with('.') && (kind.is_dir() || kind.is_symlink()) {
            out.push(name);
        }
    }
    Some(out)
}

/// The plan for this Mac.
pub fn plan() -> Plan {
    let yours = folder_names(&crate::mods::user_dir());
    let builtins: Vec<String> = folder_names(&crate::mods::builtin_dir())
        .unwrap_or_default()
        .into_iter()
        .filter(|n| crate::mods::builtin_dir().join(n).join("mod.json").is_file())
        .collect();
    plan_in(&crate::mods::support(), yours.as_deref(), &builtins, &crate::pin::is_running)
}

/// Carries a plan out, logging each step: quits the helpers, then moves
/// the apps to the Trash and removes the files.
pub fn apply(plan: &Plan) {
    for id in &plan.quit {
        if crate::pin::force_quit_in(id, &crate::mods::support().join("brokers")) > 0 {
            eprintln!("managr: cleanup: quit {id}");
        }
    }
    for app in &plan.trash {
        match crate::pin::trash(app) {
            Ok(()) => eprintln!("managr: cleanup: moved {} to the Trash", app.display()),
            Err(e) => eprintln!("managr: cleanup: {e}"),
        }
    }
    for file in &plan.remove {
        match std::fs::remove_file(file) {
            Ok(()) => eprintln!("managr: cleanup: removed {}", file.display()),
            Err(e) => eprintln!("managr: cleanup: cannot remove {}: {e}", file.display()),
        }
    }
}

/// On start, off the main thread.
pub fn start() {
    std::thread::spawn(|| apply(&plan()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(dir: &Path, folder: &str, id: &str, exe: &str) {
        let contents = dir.join(format!("{folder}.app/Contents"));
        std::fs::create_dir_all(&contents).unwrap();
        std::fs::write(
            contents.join("Info.plist"),
            format!("<plist><dict>\n  <key>CFBundleIdentifier</key><string>{id}</string>\n  <key>CFBundleExecutable</key><string>{exe}</string>\n</dict></plist>"),
        )
        .unwrap();
    }

    fn touch(dir: &Path, file: &str) {
        std::fs::write(dir.join(file), "").unwrap();
    }

    #[test]
    fn plans_only_what_managr_made_and_nothing_uses() {
        let support = std::env::temp_dir().join(format!("managr-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&support);
        let (brokers, tiles) = (support.join("brokers"), support.join("Tiles"));
        std::fs::create_dir_all(&brokers).unwrap();
        std::fs::create_dir_all(&tiles).unwrap();
        // A built-in's old helper, one from before 0021, one of yours, one
        // of a mod of yours that's gone, one not Managr's.
        app(&brokers, "Managr Music", "dev.irrg.managr.mod.music", "managr");
        app(&brokers, "Managr Menu Bar", "dev.irrg.managr.mod.menubar", "managr");
        app(&brokers, "Managr Notes", "dev.irrg.managr.mod.notes", "managr");
        app(&brokers, "Managr Gone", "dev.irrg.managr.mod.gone", "managr");
        app(&brokers, "Managr Trash", "dev.irrg.managr.mod.trash", "other");
        // Edit a Copy of a built-in: yours, so its helper stays.
        app(&brokers, "Managr Wi-Fi", "dev.irrg.managr.mod.wifi", "managr");
        for f in [
            "Managr Music.stamp", "Managr Music.lock", "music.sock", "music.run.lock", "music.start.lock",
            "Managr Notes.stamp", "Managr Notes.lock", "notes.sock", "notes.run.lock",
            "Managr Gone.stamp", "gone.sock",
            "wifi.sock",
            // A helper's notes whose app is gone; a stray build lock.
            "old-one.sock", "old-one.run.lock", "old-one.start.lock", "Managr Old One.lock",
            "Managr Building.lock",
        ] {
            touch(&brokers, f);
        }
        // A build in progress holds its lock: kept.
        let _building = crate::pin::lock_file(&brokers.join("Managr Building.lock"), false).unwrap();
        // Tiles: a gone mod's, a built-in's, yours, a running gone one, one
        // named unlike Managr names it, one not Managr's.
        app(&tiles, "desk", "dev.irrg.managr.tile.desk", "managr");
        app(&tiles, "managr-preferences", "dev.irrg.managr.tile.managr-preferences", "managr");
        app(&tiles, "notes", "dev.irrg.managr.tile.notes", "managr");
        app(&tiles, "live", "dev.irrg.managr.tile.live", "managr");
        app(&tiles, "Odd", "dev.irrg.managr.tile.odd", "managr");
        app(&tiles, "other", "com.example.other", "managr");
        for f in ["desk.stamp", "desk.lock", "managr-preferences.stamp", "notes.stamp"] {
            touch(&tiles, f);
        }
        let yours = vec!["notes".to_string(), "wifi".to_string()];
        let builtins = vec!["managr-preferences".to_string(), "music".to_string(), "rail".to_string(), "wifi".to_string()];
        let running = |id: &str| id == "dev.irrg.managr.tile.live";
        let plan = plan_in(&support, Some(&yours), &builtins, &running);
        assert_eq!(plan.quit, vec!["dev.irrg.managr.mod.menubar".to_string(), "dev.irrg.managr.mod.music".into()]);
        assert_eq!(plan.trash, vec![brokers.join("Managr Menu Bar.app"), brokers.join("Managr Music.app"), tiles.join("desk.app")]);
        let mut removed: Vec<String> = plan.remove.iter().map(|p| p.strip_prefix(&support).unwrap().to_string_lossy().into_owned()).collect();
        removed.sort();
        assert_eq!(
            removed,
            vec![
                "Tiles/desk.lock", "Tiles/desk.stamp",
                "brokers/Managr Music.lock", "brokers/Managr Music.stamp", "brokers/Managr Old One.lock",
                "brokers/music.run.lock", "brokers/music.sock", "brokers/music.start.lock",
                "brokers/old-one.run.lock", "brokers/old-one.sock", "brokers/old-one.start.lock",
            ]
        );
        // Your mods folder unreadable, or no built-ins: nothing.
        assert_eq!(plan_in(&support, None, &builtins, &running), Plan::default());
        assert_eq!(plan_in(&support, Some(&yours), &[], &running), Plan::default());
        // Case doesn't count, and herdr mods' tiles are kept.
        app(&tiles, "herdr-asks", "dev.irrg.managr.tile.herdr-asks", "managr");
        let plan = plan_in(&support, Some(&["Desk".to_string(), "Notes".into(), "wifi".into()]), &builtins, &running);
        assert!(!plan.trash.iter().any(|p| p.starts_with(&tiles)), "{:?}", plan.trash);
        let _ = std::fs::remove_dir_all(&support);
    }

    #[test]
    fn mods_folders_that_cant_be_read_are_not_empty() {
        let home = std::env::temp_dir().join(format!("managr-cleanup-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let config = home.join("config");
        std::fs::create_dir_all(config.join("mods/clock")).unwrap();
        std::fs::write(config.join("mods/.hidden"), "").unwrap();
        // A link to a disk that's gone still counts.
        std::os::unix::fs::symlink(home.join("gone/notes"), config.join("mods/notes")).unwrap();
        let mut names = folder_names(&config.join("mods")).unwrap();
        names.sort();
        assert_eq!(names, vec!["clock".to_string(), "notes".into()]);
        // No mods folder in a folder that's there: none. Through a dead
        // link, or in a folder that isn't there: unreadable.
        std::fs::remove_dir_all(config.join("mods")).unwrap();
        assert_eq!(folder_names(&config.join("mods")), Some(Vec::new()));
        std::os::unix::fs::symlink(home.join("gone"), home.join("linked")).unwrap();
        assert_eq!(folder_names(&home.join("linked/mods")), None);
        assert_eq!(folder_names(&home.join("nowhere/mods")), None);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// What the cleanup would do on this Mac, printed and not done:
    /// `cargo test --bin managr cleanup::tests::dry_run -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dry_run() {
        let plan = plan();
        for id in &plan.quit {
            println!("quit {id}");
        }
        for app in &plan.trash {
            println!("trash {}", app.display());
        }
        for file in &plan.remove {
            println!("remove {}", file.display());
        }
    }
}
