//! Launchable mods as apps of their own in `~/Applications/Managr/`
//! (decision 0035), so Spotlight, Raycast, Launchpad and Finder find them.
//!
//! Each switched-on mod with `"launch": true` (built in or yours; not
//! Preferences, which has its own place) gets a tile app there: the signed
//! clone of Managr's program a tile runs as (helper_app.rs), named by the
//! mod's title, with its icon, its tile's bundle id
//! (`dev.irrg.managr.tile.<id>`) and, in its Info.plist, the mod it shows.
//! Opened with no arguments it shows that mod (tile::launched), starting
//! Managr first if it isn't running.
//!
//! Managr keeps the folder in step on start and every few seconds: it
//! makes missing apps, brings them up to date when Managr changes (a stamp
//! in Application Support's `Apps/`, as for the other helpers), and moves
//! to the Trash the ones whose mod is switched off, gone or no longer
//! launchable. It only ever touches apps it made: a real folder (never a
//! link) whose Info.plist Managr wrote, naming a mod whose tile's bundle id
//! is the app's (`ours`). Anything else there is left alone, and its name
//! isn't taken.

use std::path::{Path, PathBuf};

use crate::{helper_app, mods, tile};

/// Where the apps go: `~/Applications/Managr` in `home`.
pub fn dir_in(home: &Path) -> PathBuf {
    home.join("Applications/Managr")
}

pub fn dir() -> PathBuf {
    dir_in(&crate::paths::home())
}

/// Managr's notes on them (stamps, locks), in Application Support:
/// nothing but the apps goes in ~/Applications/Managr.
pub fn plumbing_in(home: &Path) -> PathBuf {
    crate::paths::support_in(home).join("Apps")
}

/// A mod that should have an app.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub name: String,
    pub title: String,
    /// A Lucide name Managr ships (tile::icon_of).
    pub icon: Option<String>,
}

/// The switched-on launchable mods, as wanted now.
pub fn wanted() -> Vec<Want> {
    mods::launchable()
        .into_iter()
        .filter(|(name, _)| tile::launched_from(Some(&tile::bundle_id(name)), Some(name)).is_some())
        .map(|(name, title)| Want { icon: tile::icon_of(&name), name, title })
        .collect()
}

/// The mod an app in the folder shows, when Managr made it: a real folder
/// ending in `.app` (not a link), with a plain-file Info.plist in the
/// shape Managr writes, naming a mod (helper_app::MOD_KEY) and the
/// Managr.app it came from, whose bundle id is that mod's tile's. None for
/// anything else.
pub fn ours(app: &Path) -> Option<String> {
    let real_dir = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    if app.extension()? != "app" || !real_dir(app) || !real_dir(&app.join("Contents")) {
        return None;
    }
    let info = app.join("Contents/Info.plist");
    if !std::fs::symlink_metadata(&info).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let plist = std::fs::read_to_string(info).ok()?;
    helper_app::plist_string(&plist, helper_app::MANAGR_APP_KEY)?;
    let name = helper_app::plist_string(&plist, helper_app::MOD_KEY)?;
    let id = helper_app::plist_string(&plist, "CFBundleIdentifier")?;
    tile::launched_from(Some(&id), Some(&name))
}

/// An app's file name from its mod's title: as written, less what a file
/// name can't hold (`/`, `:`, control characters) and leading dots, at
/// most 60 characters; the mod's name when nothing's left.
pub fn file_name(title: &str, name: &str) -> String {
    let clean: String = title.chars().map(|c| if c == '/' || c == ':' || c.is_control() { ' ' } else { c }).collect();
    let clean: String = clean.trim().trim_start_matches('.').trim().chars().take(60).collect();
    let clean = clean.trim();
    format!("{}.app", if clean.is_empty() { name } else { clean })
}

/// What a sync does: apps to make or bring up to date (each mod and
/// where), Managr's apps to move to the Trash, and mods left without an
/// app (both names they could have were taken by apps not Managr's).
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub build: Vec<(Want, PathBuf)>,
    pub remove: Vec<PathBuf>,
    pub skipped: Vec<String>,
}

/// The plan for folder `dir`, holding `existing` (each app there, and its
/// mod when it's Managr's: ours), for the mods `wanted`; `keep` spares the
/// app of a mod not wanted now. Names are
/// compared ignoring case, as the file system does. A mod's app is
/// `<title>.app`, else `<title> (<name>).app` when that's taken by an app
/// not Managr's or an earlier mod.
pub fn plan(dir: &Path, wanted: &[Want], existing: &[(PathBuf, Option<String>)], keep: &dyn Fn(&str) -> bool) -> Plan {
    let key = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let foreign: Vec<String> = existing.iter().filter(|(_, m)| m.is_none()).map(|(p, _)| key(p)).collect();
    let mut wanted: Vec<&Want> = wanted.iter().collect();
    wanted.sort_by(|a, b| a.name.cmp(&b.name));
    wanted.dedup_by(|a, b| a.name == b.name);
    let mut out = Plan::default();
    let mut used: Vec<String> = Vec::new();
    for want in wanted {
        let first = file_name(&want.title, &want.name);
        let second = format!("{} ({}).app", first.trim_end_matches(".app"), want.name);
        match [first, second].into_iter().find(|n| !foreign.contains(&n.to_lowercase()) && !used.contains(&n.to_lowercase())) {
            Some(n) => {
                used.push(n.to_lowercase());
                out.build.push((want.clone(), dir.join(n)));
            }
            None => out.skipped.push(want.name.clone()),
        }
    }
    for (path, m) in existing {
        let Some(m) = m else { continue };
        let kept = out.build.iter().any(|(w, p)| w.name == *m && key(p) == key(path));
        let built_elsewhere = out.build.iter().any(|(w, _)| w.name == *m);
        // An unwanted mod's app stays while `keep` says (its mod.json can't
        // be read just now, or it has only just gone).
        if !kept && (built_elsewhere || !keep(m)) {
            out.remove.push(path.clone());
        }
    }
    out
}

/// What's in `dir`, each with its mod when it's an app Managr made.
pub fn existing(dir: &Path) -> Vec<(PathBuf, Option<String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(PathBuf, Option<String>)> = entries
        .flatten()
        .map(|e| e.path())
        // Every entry: one not Managr's (`X.APP`, a file) still takes its name.
        .map(|p| {
            let m = ours(&p);
            (p, m)
        })
        .collect();
    out.sort();
    out
}

/// Managr's app for mod `name` in `dir`, if there is one.
pub fn app_in(dir: &Path, name: &str) -> Option<PathBuf> {
    existing(dir).into_iter().find(|(_, m)| m.as_deref() == Some(name)).map(|(p, _)| p)
}

/// Managr's app for a launchable mod, made now if it's due and missing.
/// None for a mod that isn't launchable and on.
pub fn app_for(name: &str) -> Option<PathBuf> {
    if !mods::launchable().iter().any(|(n, _)| n == name) {
        return None;
    }
    if let Some(app) = app_in(&dir(), name) {
        return Some(app);
    }
    sync_now();
    app_in(&dir(), name)
}

/// What a sync needs from the world, so tests can stand in for it.
pub struct World<'a> {
    pub home: &'a Path,
    /// The Managr.app the apps run a copy of.
    pub managr: &'a Path,
    /// Makes or updates an app (helper_app::build's shape).
    pub build: &'a dyn Fn(&Path, &Path, &str, &helper_app::Spec, &Path) -> Option<bool>,
    pub trash: &'a dyn Fn(&Path) -> Result<(), String>,
    /// Tells Launch Services about an app made or changed.
    pub register: &'a dyn Fn(&Path),
    /// Whether to leave the app of a mod that isn't wanted now (plan).
    pub keep: &'a dyn Fn(&str) -> bool,
}

/// Brings `~/Applications/Managr` in `world.home` in step with `wanted`.
/// Returns what it did, a line each, for the log.
pub fn sync_in(world: &World, wanted: &[Want]) -> Result<Vec<String>, String> {
    let dir = dir_in(world.home);
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return Err(format!("{} isn't a folder (a link or a file): Managr makes no apps there", dir.display())),
        Err(_) if wanted.is_empty() => return Ok(Vec::new()),
        Err(_) => std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?,
    }
    let plan = plan(&dir, wanted, &existing(&dir), world.keep);
    let plumbing = plumbing_in(world.home);
    let mut said = Vec::new();
    // The old ones first: a renamed mod's app never exists twice.
    for app in &plan.remove {
        let m = ours(app);
        match (world.trash)(app) {
            Ok(()) => {
                said.push(format!("moved {} to the Trash (its mod is off, gone or not launchable)", app.display()));
                // Its notes go too, unless it's being made again elsewhere.
                if let Some(m) = m.filter(|m| !plan.build.iter().any(|(w, _)| w.name == *m)) {
                    let _ = std::fs::remove_file(plumbing.join(format!("{}.stamp", tile::tile_id(&m))));
                }
            }
            Err(e) => said.push(format!("cannot remove {}: {e}", app.display())),
        }
    }
    for name in &plan.skipped {
        said.push(format!("no app for {name}: both names it could have in {} are taken by apps Managr didn't make", dir.display()));
    }
    let tiles = crate::paths::support_in(world.home).join("Tiles");
    for (want, app) in &plan.build {
        // Whatever the names compared, the disk decides: anything at that
        // path (APFS ignores case and Unicode form) must be this mod's app.
        if std::fs::symlink_metadata(app).is_ok() && ours(app).as_deref() != Some(want.name.as_str()) {
            said.push(format!("no app for {}: {} is taken by something Managr didn't make", want.name, app.display()));
            continue;
        }
        let bundle = tile::bundle_id(&want.name);
        let spec = tile::spec(&want.name, &want.title, &bundle, want.icon.as_deref());
        match (world.build)(app, &plumbing, &tile::tile_id(&want.name), &spec, world.managr) {
            Some(false) => {}
            Some(true) => {
                (world.register)(app);
                said.push(format!("made {}", app.display()));
                // Its old tile app in Application Support goes: one app per
                // bundle id, or Launch Services may open either.
                let old = tiles.join(format!("{}.app", tile::tile_id(&want.name)));
                if made_as(&old, &bundle) {
                    let _ = std::fs::remove_dir_all(&old);
                    let _ = std::fs::remove_file(old.with_extension("stamp"));
                }
            }
            None => said.push(format!("cannot make {}", app.display())),
        }
    }
    Ok(said)
}

/// Whether `app` is a real folder whose Info.plist gives it `bundle_id`.
fn made_as(app: &Path, bundle_id: &str) -> bool {
    std::fs::symlink_metadata(app).is_ok_and(|m| m.is_dir())
        && std::fs::read_to_string(app.join("Contents/Info.plist")).is_ok_and(|p| helper_app::plist_string(&p, "CFBundleIdentifier").as_deref() == Some(bundle_id))
}

/// One sync at a time in this process (the timer, a tile opening).
static SYNCING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Syncs the real folder now, for this Managr.app. Only Managr itself
/// does: not a tile, a helper or a build run outside an app.
pub fn sync_now() {
    let Ok(_one) = SYNCING.lock() else { return };
    if mods::helpers_managr().is_some() {
        return;
    }
    let Some(managr) = crate::pin::app_bundle() else { return };
    // A settings.json that can't be read reads as every mod on: wait.
    if crate::settings::problem().is_some() {
        return;
    }
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    // A failed build is tried again after a while, not every few seconds.
    static FAILED: std::sync::Mutex<Option<HashMap<String, Instant>>> = std::sync::Mutex::new(None);
    // When each Managr app's mod stopped being wanted.
    static UNWANTED: std::sync::Mutex<Option<HashMap<String, Instant>>> = std::sync::Mutex::new(None);
    let build = |app: &Path, plumbing: &Path, key: &str, spec: &helper_app::Spec, managr: &Path| {
        let mut failed = FAILED.lock().unwrap_or_else(|e| e.into_inner());
        let failed = failed.get_or_insert_with(HashMap::new);
        if failed.get(key).is_some_and(|at| at.elapsed() < Duration::from_secs(300)) {
            return Some(false);
        }
        let made = helper_app::build(app, plumbing, key, spec, managr, &crate::icons::mod_icns);
        if made.is_none() {
            failed.insert(key.to_string(), Instant::now());
        } else {
            failed.remove(key);
        }
        made
    };
    let wanted = wanted();
    let keep = |m: &str| {
        // A mod.json there that doesn't parse (being edited): leave it be.
        let json = mods::dir(m).join("mod.json");
        if json.is_file() && std::fs::read_to_string(&json).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_none() {
            return true;
        }
        // Gone or off for under ten seconds (a save, a checkout): wait.
        let mut unwanted = UNWANTED.lock().unwrap_or_else(|e| e.into_inner());
        let since = *unwanted.get_or_insert_with(HashMap::new).entry(m.to_string()).or_insert_with(Instant::now);
        since.elapsed() < Duration::from_secs(10)
    };
    if let Some(unwanted) = UNWANTED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        unwanted.retain(|m, _| !wanted.iter().any(|w| w.name == *m));
    }
    let world = World { home: &crate::paths::home(), managr: &managr, build: &build, trash: &crate::pin::trash, register: &register, keep: &keep };
    match sync_in(&world, &wanted) {
        Ok(said) => said.iter().for_each(|l| eprintln!("managr: launchable apps: {l}")),
        Err(e) => {
            // Said once, not every few seconds.
            static SAID: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
            let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
            if said.as_deref() != Some(e.as_str()) {
                eprintln!("managr: launchable apps: {e}");
                *said = Some(e);
            }
        }
    }
}

/// Keeps the folder in step, from now on: at once, then every few seconds
/// (a mod switched on or off, added, removed, or its mod.json changed).
pub fn start() {
    let _ = std::thread::Builder::new().name("managr-launchable".into()).spawn(|| loop {
        sync_now();
        std::thread::sleep(std::time::Duration::from_secs(3));
    });
}

/// Tells Launch Services about an app now, so `open -b`, the rail's icon
/// and Spotlight know it without waiting for it to look.
fn register(app: &Path) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSRegisterURL(url: *const std::ffi::c_void, update: u8) -> i32;
    }
    let path = objc2_foundation::NSString::from_str(&app.to_string_lossy());
    let status = unsafe {
        let url: *mut AnyObject = msg_send![objc2::class!(NSURL), fileURLWithPath: &*path];
        LSRegisterURL(url.cast(), 1)
    };
    if status != 0 {
        eprintln!("managr: Launch Services didn't take {} ({status})", app.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("managr-launchable-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn want(name: &str, title: &str) -> Want {
        Want { name: name.into(), title: title.into(), icon: Some("wifi".into()) }
    }

    /// An app as Managr writes one (its Info.plist, nothing signed).
    fn fake_build(app: &Path, _: &Path, _: &str, spec: &helper_app::Spec, managr: &Path) -> Option<bool> {
        std::fs::create_dir_all(app.join("Contents/MacOS")).ok()?;
        let plist = helper_app::info_plist(spec, managr);
        let info = app.join("Contents/Info.plist");
        let fresh = std::fs::read_to_string(&info).ok().as_deref() != Some(plist.as_str());
        std::fs::write(info, plist).ok()?;
        Some(fresh)
    }

    fn foreign(dir: &Path, file: &str, plist: &str) -> PathBuf {
        let app = dir.join(file);
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        app
    }

    struct Run {
        trashed: RefCell<Vec<PathBuf>>,
        registered: RefCell<Vec<PathBuf>>,
    }

    fn sync(home: &Path, wanted: &[Want], run: &Run) -> Vec<String> {
        let trash = |p: &Path| {
            run.trashed.borrow_mut().push(p.to_path_buf());
            std::fs::remove_dir_all(p).map_err(|e| e.to_string())
        };
        let register = |p: &Path| run.registered.borrow_mut().push(p.to_path_buf());
        let managr = Path::new("/Applications/Managr.app");
        let world = World { home, managr, build: &fake_build, trash: &trash, register: &register, keep: &|m| m == "kept" };
        sync_in(&world, wanted).unwrap()
    }

    #[test]
    fn makes_updates_and_removes_only_its_own_apps() {
        let home = home("sync");
        let run = Run { trashed: RefCell::default(), registered: RefCell::default() };
        let dir = dir_in(&home);
        // Nothing wanted, no folder: none made.
        assert!(sync(&home, &[], &run).is_empty());
        assert!(!dir.exists());
        // Someone else's apps, one named like a mod, one claiming a mod
        // with the wrong bundle id, a link to an app of Managr's elsewhere.
        std::fs::create_dir_all(&dir).unwrap();
        let theirs = foreign(&dir, "Clock.app", "<plist><key>CFBundleIdentifier</key><string>com.example.clock</string></plist>");
        let posing = foreign(
            &dir,
            "Fake.app",
            "<key>ManagrApp</key><string>/x.app</string><key>ManagrMod</key><string>wifi</string><key>CFBundleIdentifier</key><string>com.example.fake</string>",
        );
        let elsewhere = home.join("Elsewhere.app");
        fake_build(&elsewhere, &home, "x", &tile::spec("calendar", "Calendar", &tile::bundle_id("calendar"), None), Path::new("/Applications/Managr.app"));
        std::os::unix::fs::symlink(&elsewhere, dir.join("Linked.app")).unwrap();
        assert_eq!(ours(&dir.join("Linked.app")), None);
        assert_eq!(ours(&posing), None);
        // Made: Wi-Fi as itself, Clock beside the foreign one.
        let said = sync(&home, &[want("wifi", "Wi-Fi"), want("clock", "Clock")], &run);
        assert_eq!(said.iter().filter(|l| l.starts_with("made")).count(), 2, "{said:?}");
        assert_eq!(ours(&dir.join("Wi-Fi.app")).as_deref(), Some("wifi"));
        assert_eq!(ours(&dir.join("Clock (clock).app")).as_deref(), Some("clock"));
        assert_eq!(run.registered.borrow().len(), 2);
        // Again: nothing changes.
        assert!(sync(&home, &[want("wifi", "Wi-Fi"), want("clock", "Clock")], &run).is_empty());
        // A new title: the old app goes, the new one comes.
        sync(&home, &[want("wifi", "Wireless"), want("clock", "Clock")], &run);
        assert!(!dir.join("Wi-Fi.app").exists() && ours(&dir.join("Wireless.app")).as_deref() == Some("wifi"));
        // Switched off (no longer wanted): its app goes, unless `keep`
        // spares it (a mod.json being edited, a mod only just gone).
        sync(&home, &[want("wifi", "Wireless"), want("kept", "Kept")], &run);
        sync(&home, &[want("wifi", "Wireless")], &run);
        assert!(!dir.join("Clock (clock).app").exists());
        assert_eq!(ours(&dir.join("Kept.app")).as_deref(), Some("kept"));
        // A foreign app whose name differs only in case: never written to.
        let upper = foreign(&dir, "NEW.APP", "<key>CFBundleIdentifier</key><string>com.example.new</string>");
        sync(&home, &[want("wifi", "Wireless"), want("new", "New")], &run);
        assert_eq!(std::fs::read_to_string(upper.join("Contents/Info.plist")).unwrap(), "<key>CFBundleIdentifier</key><string>com.example.new</string>");
        assert_eq!(ours(&dir.join("New (new).app")).as_deref(), Some("new"));
        // Every removal was Managr's own app.
        for p in run.trashed.borrow().iter() {
            assert!(p.ends_with("Wi-Fi.app") || p.ends_with("Clock (clock).app"), "{p:?}");
        }
        // A name the plan can't see is taken (the same name in another
        // Unicode form, which APFS treats as one): the disk decides.
        let decomposed = foreign(&dir, "Cafe\u{301}.app", "<key>CFBundleIdentifier</key><string>com.example.cafe</string>");
        let p = plan(&dir, &[want("cafe", "Caf\u{e9}")], &existing(&dir), &|_| false);
        assert_eq!(p.build[0].1, dir.join("Caf\u{e9}.app"), "the plan alone would take it");
        let said = sync(&home, &[want("wifi", "Wireless"), want("cafe", "Caf\u{e9}")], &run);
        assert!(said.iter().any(|l| l.contains("taken by something Managr didn't make")), "{said:?}");
        assert_eq!(std::fs::read_to_string(decomposed.join("Contents/Info.plist")).unwrap(), "<key>CFBundleIdentifier</key><string>com.example.cafe</string>");
        // The others are as they were.
        assert!(theirs.join("Contents/Info.plist").is_file() && posing.is_dir() && elsewhere.is_dir());
        assert!(std::fs::symlink_metadata(dir.join("Linked.app")).unwrap().file_type().is_symlink());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_folder_that_is_a_link_is_left_alone() {
        let home = home("link");
        let real = home.join("real");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(home.join("Applications")).unwrap();
        std::os::unix::fs::symlink(&real, dir_in(&home)).unwrap();
        let managr = Path::new("/Applications/Managr.app");
        let world = World { home: &home, managr, build: &fake_build, trash: &|_| Ok(()), register: &|_| {}, keep: &|_| false };
        assert!(sync_in(&world, &[want("wifi", "Wi-Fi")]).is_err());
        assert_eq!(std::fs::read_dir(&real).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn names_come_from_titles() {
        assert_eq!(file_name("Wi-Fi", "wifi"), "Wi-Fi.app");
        assert_eq!(file_name("a/b:c", "x"), "a b c.app");
        assert_eq!(file_name("..hidden", "x"), "hidden.app");
        assert_eq!(file_name(" / ", "x"), "x.app");
        assert_eq!(file_name(&"x".repeat(100), "x").len(), 64);
        // Two mods, one title: the second takes its name too.
        let p = plan(Path::new("/d"), &[want("b", "Same"), want("a", "same")], &[], &|_| false);
        assert_eq!(p.build.iter().map(|(w, p)| (w.name.as_str(), p.to_string_lossy().into_owned())).collect::<Vec<_>>(), [("a", "/d/same.app".into()), ("b", "/d/Same (b).app".to_string())]);
        // Both names taken by apps not Managr's: none.
        let taken = [(PathBuf::from("/d/Same.app"), None), (PathBuf::from("/d/same (a).app"), None)];
        assert_eq!(plan(Path::new("/d"), &[want("a", "Same")], &taken, &|_| false).skipped, ["a"]);
    }

    #[test]
    fn real_apps_are_signed_and_marked() {
        // A real build, as Managr makes one: the test program stands in for
        // Managr's, signed ad hoc with the hardened runtime.
        let home = home("real");
        let managr = home.join("Managr.app");
        std::fs::create_dir_all(managr.join("Contents/MacOS")).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), managr.join("Contents/MacOS/managr")).unwrap();
        let build = |app: &Path, plumbing: &Path, key: &str, spec: &helper_app::Spec, managr: &Path| helper_app::build(app, plumbing, key, spec, managr, &crate::icons::mod_icns);
        let world = World { home: &home, managr: &managr, build: &build, trash: &|_| Ok(()), register: &|_| {}, keep: &|_| false };
        sync_in(&world, &[want("wifi", "Wi-Fi")]).unwrap();
        let app = dir_in(&home).join("Wi-Fi.app");
        assert_eq!(ours(&app).as_deref(), Some("wifi"));
        assert!(app.join("Contents/Resources/AppIcon.icns").is_file());
        let ok = std::process::Command::new("codesign").args(["--verify", "--strict"]).arg(&app).status().unwrap().success();
        assert!(ok, "codesign --verify");
        // The stamp is in Application Support, not beside the app.
        assert!(plumbing_in(&home).join("wifi.stamp").is_file());
        assert_eq!(std::fs::read_dir(dir_in(&home)).unwrap().count(), 1);
        // Up to date: nothing is made again.
        assert!(sync_in(&world, &[want("wifi", "Wi-Fi")]).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }
}
