//! The mod model: where mods are, their mod.json and what it says,
//! switching them on and off, copies of built-ins.

use super::*;

/// Managr's plumbing in Application Support (helper apps, the socket):
/// crate::paths, where each path is defined.
pub fn support() -> PathBuf {
    crate::paths::support()
}

/// Your mods: `~/.config/managr/mods/` (crate::paths).
pub fn user_dir() -> PathBuf {
    crate::paths::mods_dir()
}

/// The built-in mods: the repo's `mods/` for a build run from the repo
/// (so edits reload live), else the copy inside the app. A tile or helper
/// app (in Application Support) has none of its own: it uses the copy in
/// the Managr.app it was made from, which its Info.plist names. Never in
/// your folder (`~/.config/managr`, which has a `mods/` of its own): what's
/// there is yours, never built in (0034).
pub fn builtin_dir() -> PathBuf {
    let exe = std::env::current_exe().ok().map(|e| std::fs::canonicalize(&e).unwrap_or(e));
    builtin_beside(exe.as_deref(), &crate::paths::home())
        .or_else(|| helpers_managr().map(|app| app.join("Contents/Resources/mods")).filter(|d| d.is_dir()))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mods"))
}

/// The built-ins for the program `exe` (canonical): the repo's `mods/` it
/// was built in, else its app's. None for a program in your folder
/// (`home`'s ~/.config/managr), or found through one.
pub(super) fn builtin_beside(exe: Option<&std::path::Path>, home: &std::path::Path) -> Option<PathBuf> {
    let exe = exe.filter(|e| !crate::paths::in_config_of(home, e))?;
    let repo = exe.ancestors().find(|a| a.join("mods").is_dir() && a.join("app").is_dir()).map(|a| a.join("mods"));
    let bundled = exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(|a| a.join("Contents/Resources/mods"));
    repo.or(bundled.filter(|d| d.is_dir())).filter(|d| !crate::paths::in_config_of(home, d))
}

/// In a tile or helper app, the Managr.app it was made from, which its
/// Info.plist names (helper_app.rs), when that's an app with Managr's
/// bundle id, outside your folder and Application Support's. None in
/// Managr itself.
pub fn helpers_managr() -> Option<PathBuf> {
    managr_named(own_info(crate::helper_app::MANAGR_APP_KEY))
        .filter(|app| !crate::paths::in_config(app) && !crate::paths::in_support(app))
        .filter(|app| crate::script_check::bundle_id(&app.to_string_lossy()).as_deref() == Some("dev.irrg.managr"))
}

/// An app a helper's Info.plist names: an absolute path to an app, with
/// no `..`, nothing else.
pub(super) fn managr_named(managr: Option<String>) -> Option<PathBuf> {
    let app = PathBuf::from(managr?);
    let plain = app.components().all(|c| matches!(c, std::path::Component::RootDir | std::path::Component::Normal(_)));
    (app.is_absolute() && plain && app.extension().is_some_and(|e| e == "app")).then_some(app)
}

/// A string from this process's own bundle's Info.plist.
pub fn own_info(key: &str) -> Option<String> {
    use objc2_foundation::{NSBundle, NSString};
    let value = NSBundle::mainBundle().objectForInfoDictionaryKey(&NSString::from_str(key))?;
    value.downcast::<NSString>().ok().map(|s| s.to_string())
}

/// The size a mod's tile opens at, when its mod.json says (`"tile":
/// { "width", "height" }`); else the tile fits what it draws.
pub fn tile_size(name: &str) -> Option<(f32, f32)> {
    let t = manifest(name).get("tile").cloned()?;
    let n = |k: &str| t.get(k).and_then(|v| v.as_f64()).filter(|v| *v >= 200.).map(|v| v as f32);
    Some((n("width")?, n("height")?))
}


/// The mod Preferences is: always the built-in one, so a broken copy of
/// yours can't lock you out of the place you'd fix it.
pub const PREFERENCES: &str = "managr-preferences";

/// A mod's folder: yours, if you have one by that name (it overrides the
/// built-in), else the built-in one. Never yours for Preferences.
pub fn dir(name: &str) -> PathBuf {
    // A check of a mod outside your mods folder reads built-ins only.
    if super::checking() && !super::check_reads_yours() {
        return builtin_dir().join(name);
    }
    let mine = user_dir().join(name);
    if !name.is_empty() && name != PREFERENCES && mine.join("mod.json").is_file() {
        return mine;
    }
    builtin_dir().join(name)
}

pub(super) const DISABLED: &str = "disabled_mods";

/// Whether a mod is on (Preferences › Mods).
pub fn is_enabled(name: &str) -> bool {
    is_fixed(name) || crate::settings::get(name, "enabled").and_then(|v| v.as_bool()) != Some(false)
}

/// Turns a mod on or off; routes are re-read at once.
pub fn set_enabled(name: &str, on: bool) {
    // On is the default: only off is written down.
    crate::settings::set(name, "enabled", if on { serde_json::Value::Null } else { serde_json::Value::Bool(false) });
}

/// A mod's name as a folder in the mods folder: never empty, `.`, `..` or
/// with a `/` (an empty one would be the whole mods folder).
pub(super) fn plain_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']);
    if ok { Ok(()) } else { Err(format!("{name:?} isn't a mod's name")) }
}

/// Copies a built-in mod into your mods folder, to work on there (yours
/// wins over the built-in by name), and returns where it went.
pub fn copy_builtin(name: &str) -> Result<PathBuf, String> {
    plain_name(name)?;
    let (src, dst) = (builtin_dir().join(name), user_dir().join(name));
    crate::paths::real_dir(&user_dir())?;
    if std::fs::symlink_metadata(&dst).is_ok() {
        return Err(format!("you already have a mod called {name}"));
    }
    copy_dir(&src, &dst).map_err(|e| format!("cannot copy {name}: {e}"))?;
    Ok(dst)
}

/// Moves your copy of a built-in mod to the Trash, so the built-in one
/// shows again.
pub fn drop_copy(name: &str) -> Result<(), String> {
    plain_name(name)?;
    // Not through a linked mods folder.
    let mods = user_dir();
    let dir = mods.join(name);
    let real = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    if !real(&mods) || !real(&dir) || !dir.join("mod.json").is_file() {
        return Err(format!("you have no copy of {name}"));
    }
    // The Finder's Trash, on whichever disk the folder is.
    crate::pin::trash(&dir).map_err(|e| format!("cannot move {name} to the Trash: {e}"))
}

/// Moves a mod you made (not a copy of a built-in: that's drop_copy) to
/// the Trash, with the helper apps made for it (its permissions helper in
/// `brokers/`, quit first if running, with its socket and locks; its
/// tile's in `Tiles/`; its app in ~/Applications/Managr),
/// and takes it out of the rail's `items`, `sections` and kept apps in
/// settings.json. Its settings block and storage stay, for if it comes
/// back.
pub fn remove_mod(name: &str) -> Result<(), String> {
    let builtin = |n: &str| builtin_dir().join(n).join("mod.json").is_file();
    remove_mod_in(&user_dir(), &support(), &crate::launchable::dir(), name, &builtin, &crate::pin::trash, &crate::broker::quit_helper)
}

/// A name Remove takes: letters, digits and dashes, starting with a letter
/// or digit (as New Mod makes them), so its folder and helpers' names are
/// the name itself.
pub(super) fn removable_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok { Ok(()) } else { Err(format!("{name:?} isn't a name Managr removes: move its folder to the Trash in Finder")) }
}

/// remove_mod with your mods folder (`mods`), Managr's folder in
/// Application Support (`support`, its helper apps), ~/Applications/Managr
/// (`apps`, launchable mods' apps), the built-ins, the Trash and a way to
/// quit a mod's running helper given.
pub(super) fn remove_mod_in(
    mods: &std::path::Path,
    support: &std::path::Path,
    apps: &std::path::Path,
    name: &str,
    builtin: &dyn Fn(&str) -> bool,
    trash: &dyn Fn(&std::path::Path) -> Result<(), String>,
    quit: &dyn Fn(&str),
) -> Result<(), String> {
    removable_name(name)?;
    if name == PREFERENCES || builtin(name) {
        return Err(format!("{name} is built in: Use Built-in drops your copy"));
    }
    // Not through a linked mods folder.
    if !std::fs::symlink_metadata(mods).is_ok_and(|m| m.is_dir()) {
        return Err(format!("you have no mod called {name}"));
    }
    let dir = mods.join(name);
    let real = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir());
    if !real || !dir.join("mod.json").is_file() {
        return Err(format!("you have no mod called {name}"));
    }
    // Only an app whose Info.plist says it's this mod's.
    let made_for = |app: &std::path::Path, id: &str| {
        std::fs::symlink_metadata(app).is_ok_and(|m| m.is_dir())
            && std::fs::read_to_string(app.join("Contents/Info.plist")).is_ok_and(|p| p.contains(&format!("<string>{id}</string>")))
    };
    let broker = crate::broker::helper_of(&support.join("brokers"), name);
    let tile = support.join("Tiles").join(format!("{}.app", crate::tile::tile_id(name)));
    let tile = made_for(&tile, &crate::tile::bundle_id(name)).then_some(tile);
    // Only an app Managr made for this mod (launchable::ours).
    let launchable = crate::launchable::app_in(apps, name);
    trash(&dir).map_err(|e| format!("cannot move {name} to the Trash: {e}"))?;
    // No helper starts for it while its helper goes (broker::call_within
    // takes this lock to start one, and then finds the mod gone).
    let brokers = support.join("brokers");
    let _starting = crate::broker::notes_of(&brokers, name)
        .and_then(|notes| notes.into_iter().find(|n| n.to_string_lossy().ends_with(".start.lock")))
        .filter(|_| brokers.is_dir())
        .and_then(|lock| crate::pin::lock_file(&lock, true));
    // Its helper, if it's running, before its app goes.
    quit(name);
    let mut problems = Vec::new();
    for app in broker.into_iter().chain(tile) {
        match trash(&app) {
            // Its stamp and build lock, beside it, are Managr's notes on
            // what it was made from.
            Ok(()) => {
                let _ = std::fs::remove_file(app.with_extension("stamp"));
                let _ = std::fs::remove_file(app.with_extension("lock"));
            }
            Err(e) => problems.push(e),
        }
    }
    // The helper's socket and locks, whether or not its app was there.
    for note in crate::broker::notes_of(&brokers, name).unwrap_or_default() {
        if std::fs::symlink_metadata(&note).is_ok_and(|m| !m.is_dir()) {
            let _ = std::fs::remove_file(&note);
        }
    }
    if let Some(app) = launchable {
        match trash(&app) {
            // Its stamp is in Application Support's Apps/.
            Ok(()) => {
                let _ = std::fs::remove_file(support.join("Apps").join(format!("{}.stamp", crate::tile::tile_id(name))));
            }
            Err(e) => problems.push(e),
        }
    }
    if let Err(e) = forget_in_rail(name) {
        problems.push(format!("the rail still lists it: {e}"));
    }
    if problems.is_empty() { Ok(()) } else { Err(format!("{name} is in the Trash, but {}", problems.join("; "))) }
}

/// Takes a mod out of the rail's `items` and `sections`, where they're
/// set, through settings.json's syntax tree: comments are kept, inside
/// the lists too (settings::set edits them entry by entry).
pub(super) fn forget_in_rail(name: &str) -> Result<(), String> {
    if let Some(items) = crate::settings::get("rail", "items")
        && let Some(kept) = list_without(&items, name)
    {
        crate::settings::try_set("rail", "items", kept)?;
    }
    if let Some(sections) = crate::settings::get("rail", "sections")
        && let Some(kept) = sections_without(&sections, name)
    {
        crate::settings::try_set("rail", "sections", kept)?;
    }
    // The default rail's kept apps, while `sections` isn't set.
    if let Some(pinned) = crate::settings::get("windows", "pinned")
        && let Some(kept) = list_without(&pinned, &crate::tile::bundle_id(name))
    {
        crate::settings::try_set("windows", "pinned", kept)?;
    }
    Ok(())
}

/// A list of names without `name`, if it was in it.
pub(super) fn list_without(list: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    let all = list.as_array()?;
    let kept: Vec<serde_json::Value> = all.iter().filter(|v| v.as_str() != Some(name)).cloned().collect();
    (kept.len() != all.len()).then_some(serde_json::Value::Array(kept))
}

/// The rail's sections without mod `name`, if it was in them: its `{ mod }`
/// sections go, it leaves `{ items }` sections (one left empty goes), and
/// its app (its tile's bundle id) leaves kept apps.
pub(super) fn sections_without(sections: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    let all = sections.as_array()?;
    let mut changed = false;
    let mut out = Vec::new();
    for section in all {
        if section.get("mod").and_then(|m| m.as_str()) == Some(name) {
            changed = true;
            continue;
        }
        if let Some(kept) = section.get("items").and_then(|i| list_without(i, name)) {
            changed = true;
            if kept.as_array().is_some_and(|k| k.is_empty()) {
                continue;
            }
            let mut section = section.clone();
            section["items"] = kept;
            out.push(section);
            continue;
        }
        // Its app, kept in an apps section (`{ apps }`, or the apps mod
        // with `props.apps`): the section stays, even empty.
        let app = crate::tile::bundle_id(name);
        let kept_in = |s: &serde_json::Value| s.get("apps").and_then(|a| list_without(a, &app));
        if let Some(kept) = kept_in(section) {
            changed = true;
            let mut section = section.clone();
            section["apps"] = kept;
            out.push(section);
            continue;
        }
        if section.get("mod").and_then(|m| m.as_str()) == Some("apps")
            && let Some(kept) = section.get("props").and_then(kept_in)
        {
            changed = true;
            let mut section = section.clone();
            section["props"]["apps"] = kept;
            out.push(section);
            continue;
        }
        out.push(section.clone());
    }
    changed.then_some(serde_json::Value::Array(out))
}

pub fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Whether a mod is yours (in your mods folder, ~/.config/managr/mods)
/// rather than built in.
pub fn is_yours(name: &str) -> bool {
    user_dir().join(name).join("mod.json").is_file()
}

/// Where routes place a mod, in words for people, by each host's title:
/// "In the popover: all other apps", "In the rail: Music".
pub fn placements(name: &str) -> Vec<String> {
    routes()
        .iter()
        .filter_map(|r| {
            let hosts: Vec<&str> = [(r.rail.as_deref(), "rail"), (r.popover.as_deref(), "popover")]
                .into_iter()
                .filter(|(m, _)| *m == Some(name))
                .map(|(_, host)| host)
                .collect();
            if hosts.is_empty() {
                return None;
            }
            let places: Vec<String> = hosts.iter().map(|h| host_phrase(&title(h).unwrap_or_else(|| h.to_string()))).collect();
            let apps: Vec<String> = r.matches.iter().map(|m| app_words(m)).collect();
            Some(format!("In {}: {}", places.join(" and "), apps.join(", ")))
        })
        .collect()
}

/// A host's title as a place in a sentence: "Rail" is "the rail"; a title
/// with capitals past its first letter ("Mission Control") keeps them.
/// Preferences words its sections the same way (prefs.js, hostPhrase).
pub fn host_phrase(title: &str) -> String {
    let title = title.trim();
    let mut chars = title.chars();
    let Some(first) = chars.next() else { return "the host".into() };
    let rest: String = chars.collect();
    if rest.chars().any(|c| c.is_uppercase()) {
        return format!("the {title}");
    }
    format!("the {}{rest}", first.to_lowercase())
}

/// One route pattern in words: `*` is all other apps, a bundle id is the
/// app's name, a pattern says so.
pub(super) fn app_words(pattern: &str) -> String {
    if pattern == "*" {
        return "all other apps".into();
    }
    if pattern.contains('*') {
        return format!("apps matching {pattern}");
    }
    crate::pin::app_path(pattern)
        .and_then(|p| std::path::Path::new(&p).file_stem().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_else(|| pattern.to_string())
}

/// Every mod's name, yours and built in.
pub fn names() -> Vec<String> {
    // Asked for every frame (routes, the menu bar's tiles): looked up again
    // at most once a second.
    thread_local! {
        static NAMES: std::cell::RefCell<Option<(std::time::Instant, Vec<String>)>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(names) = NAMES.with_borrow(|n| n.as_ref().filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)).map(|(_, v)| v.clone())) {
        return names;
    }
    let mut out: Vec<String> = [user_dir(), builtin_dir()]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| e.path().join("mod.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out.dedup();
    NAMES.with_borrow_mut(|n| *n = Some((std::time::Instant::now(), out.clone())));
    out
}

/// What two mods' app ids clash on: their tile id (tile.rs; the helper's
/// id is the same for any name a helper is made for), ignoring case, as
/// macOS's bundle ids and file names do.
fn id_key(name: &str) -> String {
    crate::tile::tile_id(name).to_ascii_lowercase()
}

/// The mod among `all` (each name, whether it's built in, and whether an
/// app was made for it already) that mod `name` gives way to: one whose
/// app id (tile and helper bundle ids, its app's name) would be the same,
/// because their names differ only in characters that become `-` (or in
/// case). The one kept is the built-in, else the one Managr made an app
/// for (so it keeps that app, and the permissions given to it), else the
/// one whose name is its id unchanged, else the first by name: the same
/// mod every time. None when `name` keeps its id.
pub(super) fn id_clash_among(name: &str, all: &[(String, bool, bool)]) -> Option<String> {
    let key = id_key(name);
    let rank = |n: &str, built_in: bool, has_app: bool| (!built_in, !has_app, crate::tile::tile_id(n) != n, n.to_string());
    let me = all.iter().find(|(n, _, _)| n == name).map_or_else(|| rank(name, false, false), |(n, b, a)| rank(n, *b, *a));
    all.iter()
        .filter(|(n, _, _)| n != name && id_key(n) == key)
        .map(|(n, b, a)| rank(n, *b, *a))
        .filter(|r| *r < me)
        .min()
        .map(|(_, _, _, n)| n)
}

/// Whether Managr made an app for mod `name`: its tile's in Application
/// Support's `Tiles/` naming it, or its app in ~/Applications/Managr.
fn has_app(name: &str) -> bool {
    let tile = support().join("Tiles").join(format!("{}.app", crate::tile::tile_id(name)));
    let names_it = std::fs::read_to_string(tile.join("Contents/Info.plist"))
        .ok()
        .and_then(|p| crate::helper_app::plist_string(&p, crate::helper_app::MOD_KEY))
        .is_some_and(|m| m == name);
    names_it || crate::launchable::app_in(&crate::launchable::dir(), name).is_some()
}

/// The mod whose app id `name` would share (id_clash_among), among the
/// mods there are, with `name` among them even if it isn't installed.
pub fn id_clash(name: &str) -> Option<String> {
    let key = id_key(name);
    let all: Vec<(String, bool, bool)> = names()
        .into_iter()
        .filter(|n| id_key(n) == key)
        .map(|n| {
            let b = builtin_dir().join(&n).join("mod.json").is_file();
            let a = has_app(&n);
            (n, b, a)
        })
        .collect();
    if all.iter().all(|(n, _, _)| n == name) {
        return None;
    }
    id_clash_among(name, &all)
}

/// Why a mod isn't used when its app id clashes with `other`'s.
pub fn id_clash_message(name: &str, other: &str) -> String {
    format!(
        "{name} isn't used: its app would be {}, the same as {other}'s (characters other than letters, digits and dashes become \"-\"). Rename {name}'s folder.",
        crate::tile::bundle_id(name)
    )
}

/// What providers can provide (`"provides"` in mod.json).
pub const KINDS: &[&str] = &["spaces"];

/// What a mod provides (`"provides"` in its mod.json), if it's a kind
/// Managr knows.
pub fn provides(name: &str) -> Option<String> {
    manifest(name).get("provides").and_then(|p| p.as_str()).filter(|p| KINDS.contains(p)).map(String::from)
}

/// The switched-on mod providing `kind`, or None: with more than one on,
/// a built-in one (not your copy) first, then the first by name. A mod of
/// yours takes over only once the built-in one is switched off.
pub fn provider(kind: &str) -> Option<String> {
    let mut list: Vec<(bool, String)> = names().into_iter().map(|n| (!is_trusted(&n), n)).collect();
    list.sort();
    first_provider(kind, list.into_iter().map(|(_, n)| {
        let p = provides(&n);
        let on = p.is_some() && is_enabled(&n);
        (n, p, on)
    }))
}

/// The rule: the first (by name, as listed) that's on and provides `kind`.
pub(super) fn first_provider(kind: &str, mods: impl IntoIterator<Item = (String, Option<String>, bool)>) -> Option<String> {
    mods.into_iter().find(|(_, p, on)| *on && p.as_deref() == Some(kind)).map(|(n, _, _)| n)
}

/// Where a mod can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    Rail,
    Popover,
}

/// A mod's `mod.json`, or null.
pub(super) fn manifest(name: &str) -> serde_json::Value {
    // Read for nearly every question about a mod, many per frame: from
    // disk at most once a second each (edits still show within a second).
    thread_local! {
        static MANIFESTS: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, serde_json::Value)>> = Default::default();
    }
    if let Some(m) = MANIFESTS.with_borrow(|c| c.get(name).filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1)).map(|(_, m)| m.clone())) {
        return m;
    }
    let m: serde_json::Value = std::fs::read_to_string(dir(name).join("mod.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    MANIFESTS.with_borrow_mut(|c| c.insert(name.to_string(), (std::time::Instant::now(), m.clone())));
    m
}

/// How a mod's own box looks: `"surface"` in its `mod.json`. Rust draws
/// it (native glass can't come from a script); the mod decides it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// Liquid Glass behind it (where macOS has it), else a solid fill.
    pub glass: bool,
    /// How much of the palette's color lies over the glass, 0 to 1.
    pub tint: f32,
    pub radius: f32,
    /// A thin bright edge.
    pub edge: bool,
    pub shadow: bool,
}

impl Surface {
    fn from(v: &serde_json::Value) -> Option<Surface> {
        let v = v.get("surface")?;
        let d = Surface::default();
        let num = |k: &str, or: f32| v.get(k).and_then(|x| x.as_f64()).map_or(or, |x| x as f32);
        let flag = |k: &str, or: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(or);
        Some(Surface {
            glass: flag("glass", d.glass),
            tint: num("tint", d.tint).clamp(0., 1.),
            radius: num("radius", d.radius).max(0.),
            edge: flag("edge", d.edge),
            shadow: flag("shadow", d.shadow),
        })
    }
}

impl Default for Surface {
    fn default() -> Self {
        Surface { glass: true, tint: 0.2, radius: 12., edge: true, shadow: true }
    }
}

thread_local! {
    /// Surfaces as last read, for a second: they're asked for every frame.
    static SURFACES: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, Option<Surface>)>> = Default::default();
}

/// A mod's surface, if it declares one. Read again within a second of an
/// edit, so a changed `mod.json` shows without a restart.
pub fn surface(name: &str) -> Option<Surface> {
    SURFACES.with_borrow_mut(|cache| {
        if let Some((at, s)) = cache.get(name)
            && at.elapsed() < std::time::Duration::from_secs(1)
        {
            return *s;
        }
        // The mod's own surface, then yours from settings.json on top
        // (not in a check, which never reads settings.json).
        let mut m = manifest(name);
        let mine = if super::checking() { None } else { crate::settings::get(name, "surface") };
        if let Some(serde_json::Value::Object(mine)) = mine {
            if !m.is_object() {
                m = serde_json::json!({});
            }
            let base = m.as_object_mut().unwrap().entry("surface").or_insert_with(|| serde_json::json!({}));
            if let serde_json::Value::Object(base) = base {
                base.extend(mine);
            }
        }
        let s = Surface::from(&m);
        cache.insert(name.to_string(), (std::time::Instant::now(), s));
        s
    })
}


/// A service: a built-in mod that draws nothing (the windows service), only
/// keeps its settings.
pub fn is_service(name: &str) -> bool {
    manifest(name).get("service").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// Part of Managr: can't be switched off (the window preview, popovers'
/// default content). Hosts and services are fixed too.
pub fn is_fixed(name: &str) -> bool {
    let m = manifest(name);
    ["fixed", "host", "service"].iter().any(|k| m.get(*k).and_then(|x| x.as_bool()).unwrap_or(false))
}

/// Whether a mod is installed (yours or built in).
pub fn exists(name: &str) -> bool {
    mod_name_ok(name) && dir(name).join("mod.json").is_file()
}

/// A name a mod can have: letters, digits, `-`, `_` and `.` (not first,
/// never `..`), so it's one folder
/// and never a path (`../x`, `a/b`). Names a mod passes (`Mod()`,
/// `openSurface()`, `openTile()`) are checked with it.
pub fn mod_name_ok(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}


/// A host: one of Managr's own mods that's a place others go (the rail,
/// popovers), `"host": true` in its mod.json. Its `main.js` draws other
/// mods with `Mod()`; it's always on, and Preferences calls it "A place
/// mods go". (The windows mod is a service, not a host.)
pub fn is_host(name: &str) -> bool {
    manifest(name).get("host").and_then(|x| x.as_bool()).unwrap_or(false)
}

/// The mod spec this Managr implements (mods/README.md). 0.x may break
/// between versions; from 1.0, every 1.x only adds.
pub const SPEC: (u32, u32) = (0, 6);

/// A spec version, "0.1" → (0, 1).
pub(super) fn parse_spec(v: &str) -> Option<(u32, u32)> {
    let (major, minor) = v.trim().split_once('.').unwrap_or((v.trim(), "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The spec a mod was written for, when it's newer than this Managr's:
/// it may use something not here yet.
pub fn newer_spec(name: &str) -> Option<String> {
    let v = manifest(name).get("spec")?.as_str()?.to_string();
    (parse_spec(&v)? > SPEC).then_some(v)
}

/// A tile's mod, from its window title ("Managr · Wi-Fi" → "wifi"): the
/// mod whose `mod.json` title matches, else none.
pub fn by_tile_title(window_title: &str) -> Option<String> {
    let title = window_title.strip_prefix("Managr · ")?;
    names().into_iter().find(|name| manifest(name).get("title").and_then(|x| x.as_str()) == Some(title))
}

/// A mod's icon (`"icon"` in its `mod.json`: a Lucide icon name).
pub fn icon(name: &str) -> Option<String> {
    manifest(name).get("icon")?.as_str().map(String::from)
}

/// A mod's title, from its `mod.json`.
pub fn title(name: &str) -> Option<String> {
    manifest(name).get("title")?.as_str().map(String::from)
}

/// A mod made of others, stacked top to bottom (`"stack"` in its
/// `mod.json`): each runs on its own, with its own permissions and props.
/// `herdr:<mod>` names one of herdr-app's mods.
pub fn stack(name: &str) -> Option<Vec<String>> {
    stack_of(&manifest(name))
}

pub(super) fn stack_of(m: &serde_json::Value) -> Option<Vec<String>> {
    let list: Vec<String> = m.get("stack")?.as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect();
    (!list.is_empty()).then_some(list)
}

/// Mods to offer as "Open <title>" (`"launch": true`), as (name, title).
pub fn launchable() -> Vec<(String, String)> {
    launchable_where(is_enabled)
}

/// The launchable mods a fresh Managr has (every mod on), for a check.
pub fn launchable_fresh() -> Vec<(String, String)> {
    launchable_where(|_| true)
}

/// Whether a launchable mod's rail card and item menu offer Open as Window
/// (`"popOut"` in its mod.json; on unless it's `false`).
pub fn pops_out(name: &str) -> bool {
    manifest(name).get("popOut").and_then(|x| x.as_bool()) != Some(false)
}

fn launchable_where(on: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = names()
        .into_iter()
        .filter_map(|name| {
            let m = manifest(&name);
            // Preferences has its own place (the menu's Preferences…).
            (m.get("launch").and_then(|x| x.as_bool()) == Some(true) && on(&name) && name != PREFERENCES && id_clash(&name).is_none())
                .then(|| (name.clone(), m.get("title").and_then(|x| x.as_str()).unwrap_or(&name).to_string()))
        })
        .collect();
    out.sort();
    out
}
/// Whether a mod declared it writes another mod's settings (`"writes"` in
/// its mod.json), as the apps mod writes the windows mod's pinned apps.
/// Whether a mod is trusted: built in and not overridden by a copy of
/// yours (Preferences always is). Trusted mods use Managr's own
/// permissions; yours go through a helper app of their own (broker.rs).
/// Decided once, when the mod loads.
pub fn is_trusted(name: &str) -> bool {
    trusted_by(name, is_yours(name), builtin_dir().join(name).join("mod.json").is_file())
}

/// Managr's own windows that ask for approval (MAN-41, decision 0046):
/// above every surface and tile of a mod you add (pin::APPROVAL_WINDOW_LEVEL),
/// key when they open, and their guarded buttons (managr/ui) work only
/// once the window has been clear a moment. A gatekeeper card joins here.
pub const APPROVAL_MODS: &[&str] = &[PREFERENCES, crate::setup::MOD];

/// Whether `name`, opened by Managr (never by a mod of yours), is one of
/// its approval windows: listed, and the built-in one.
pub fn asks_approval(name: &str) -> bool {
    APPROVAL_MODS.contains(&name) && is_trusted(name)
}

/// The rule: built in, and no copy of yours by that name (Preferences
/// ignores yours, so it stays trusted).
pub(super) fn trusted_by(name: &str, yours: bool, builtin: bool) -> bool {
    builtin && (name == PREFERENCES || !yours)
}

/// What a mod declares it uses (`capabilities` in its mod.json).
pub fn capabilities(name: &str) -> Vec<String> {
    capabilities_of(&manifest(name))
}


pub(super) fn capabilities_of(m: &serde_json::Value) -> Vec<String> {
    capabilities_with_why(m).into_iter().map(|(n, _)| n).collect()
}

/// Each capability with its reason: `"calendar"` or `{ "name": "calendar",
/// "why": "…" }` (a bare string has none).
pub fn capabilities_with_why(m: &serde_json::Value) -> Vec<(String, Option<String>)> {
    let list = m.get("capabilities").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    list.iter()
        .filter_map(|c| match c {
            serde_json::Value::String(n) => Some((n.clone(), None)),
            o => {
                let name = o.get("name")?.as_str()?.to_string();
                let why = o.get("why").and_then(|w| w.as_str()).map(str::trim).filter(|w| !w.is_empty()).map(String::from);
                Some((name, why))
            }
        })
        .collect()
}

/// A mod's capabilities with reasons, from its mod.json now.
pub fn capability_reasons(name: &str) -> Vec<(String, Option<String>)> {
    capabilities_with_why(&manifest(name))
}

/// `capabilities_with_why` from the mod.json in `dir`, read now.
pub fn capabilities_with_why_in(dir: &std::path::Path) -> Vec<(String, Option<String>)> {
    let m = std::fs::read_to_string(dir.join("mod.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    capabilities_with_why(&m)
}

/// Every field a mod.json may have (mods/README.md section 2; `fixed`,
/// `host` and `service` are for Managr's own mods).
pub const FIELDS: &[&str] = &["spec", "title", "description", "icon", "card", "launch", "tile", "surface", "settings", "capabilities", "provides", "writes", "stack", "opens", "fixed", "host", "service", "length", "popOut"];

/// The kinds of setting a schema can declare (section 2a).
pub const SETTING_TYPES: &[&str] = &["boolean", "number", "string", "choice", "list", "object"];

/// What's wrong with a mod.json, by the rules Managr reads it with, each as
/// a sentence naming the field. Empty when it's fine. `yours`: a mod in
/// your mods folder, whose capabilities each need a `why`.
pub fn problems(m: &serde_json::Value, yours: bool) -> Vec<String> {
    use serde_json::Value;
    let mut out = Vec::new();
    let Some(fields) = m.as_object() else {
        return vec!["mod.json must be an object ({ … })".into()];
    };
    for key in fields.keys() {
        if !FIELDS.contains(&key.as_str()) {
            out.push(format!("\"{key}\" isn't a mod.json field (fields: {})", FIELDS.join(", ")));
        }
    }
    match m.get("spec") {
        None => out.push(format!("\"spec\" is missing: add \"spec\": \"{}.{}\"", SPEC.0, SPEC.1)),
        Some(Value::String(v)) => match parse_spec(v) {
            None => out.push(format!("\"spec\" is {v:?}: write it as \"{}.{}\"", SPEC.0, SPEC.1)),
            Some(s) if s > SPEC => out.push(format!("\"spec\" is {v:?}, newer than this Managr's {}.{}", SPEC.0, SPEC.1)),
            Some(_) => {}
        },
        Some(_) => out.push(format!("\"spec\" must be a string, such as \"{}.{}\"", SPEC.0, SPEC.1)),
    }
    for key in ["title", "icon"] {
        match m.get(key) {
            Some(Value::String(s)) if !s.trim().is_empty() => {}
            Some(_) => out.push(format!("\"{key}\" must be a non-empty string")),
            None => out.push(format!("\"{key}\" is missing")),
        }
    }
    if let Some(Value::String(icon)) = m.get("icon")
        && !icon.trim().is_empty()
        && !crate::assets::has_icon(icon)
    {
        out.push(format!("\"icon\" {icon:?} isn't a Lucide icon Managr ships (names like \"timer\", \"music\", \"calendar\")"));
    }
    if m.get("description").is_some_and(|d| !d.as_str().is_some_and(|d| !d.trim().is_empty() && !d.contains('\n'))) {
        out.push("\"description\" must be one line of text, saying what the mod shows".into());
    }
    for key in ["card", "launch", "popOut", "fixed", "host", "service"] {
        if m.get(key).is_some_and(|v| !v.is_boolean()) {
            out.push(format!("\"{key}\" must be true or false"));
        }
    }
    if let Some(t) = m.get("tile") {
        let ok = |k: &str| t.get(k).and_then(|v| v.as_f64()).is_some_and(|v| v >= 200.);
        if !t.is_object() || !ok("width") || !ok("height") {
            out.push("\"tile\" must be { \"width\": …, \"height\": … }, each a number of points, 200 or more".into());
        }
    }
    if m.get("length").is_some_and(|v| !v.as_f64().is_some_and(|v| v.is_finite() && v > 0.)) {
        out.push("\"length\" must be a positive number of points (its length along the rail as a section, at the standard icon size)".into());
    }
    if let Some(p) = m.get("provides")
        && !p.as_str().is_some_and(|p| KINDS.contains(&p))
    {
        out.push(format!("\"provides\" must be one of: {}", KINDS.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")));
    }
    let strings = |v: &Value| v.as_array().is_some_and(|l| l.iter().all(Value::is_string));
    if m.get("opens").is_some_and(|w| !strings(w)) {
        out.push("\"opens\" must be a list of mod names, such as [\"popover\"]".into());
    }
    if m.get("writes").is_some_and(|w| !strings(w)) {
        out.push("\"writes\" must be a list of mod names, such as [\"windows\"]".into());
    }
    if m.get("stack").is_some() && stack_of(m).is_none_or(|_| !strings(&m["stack"])) {
        out.push("\"stack\" must be a non-empty list of mod names".into());
    }
    if let Some(s) = m.get("surface") {
        match s.as_object() {
            None => out.push("\"surface\" must be an object".into()),
            Some(o) => {
                for (k, v) in o {
                    let ok = match k.as_str() {
                        "glass" | "edge" | "shadow" => v.is_boolean(),
                        "tint" | "radius" => v.is_number(),
                        _ => true,
                    };
                    if !ok {
                        out.push(format!("\"surface\".\"{k}\" has the wrong type"));
                    }
                }
            }
        }
    }
    if let Some(s) = m.get("settings") {
        match s.as_object() {
            None => out.push("\"settings\" must be an object of settings".into()),
            Some(o) => {
                for (key, field) in o {
                    let at = format!("setting \"{key}\"");
                    let Some(f) = field.as_object() else {
                        out.push(format!("{at} must be an object with \"type\", \"default\" and \"title\""));
                        continue;
                    };
                    match f.get("type").and_then(|t| t.as_str()) {
                        Some(t) if SETTING_TYPES.contains(&t) => {
                            if t == "choice" && !f.get("options").is_some_and(|o| o.as_array().is_some_and(|l| !l.is_empty())) {
                                out.push(format!("{at} is a choice: it needs \"options\""));
                            }
                        }
                        _ => out.push(format!("{at} needs a \"type\": one of {}", SETTING_TYPES.join(", "))),
                    }
                    // A kind of provider, or another of this mod's settings.
                    let needs_ok = |n: &str| KINDS.contains(&n) || (n != key.as_str() && o.contains_key(n));
                    if f.get("needs").is_some_and(|n| !n.as_str().is_some_and(needs_ok)) {
                        out.push(format!(
                            "{at}: \"needs\" must be {} or the name of another of this mod's settings",
                            KINDS.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ")
                        ));
                    }
                    if !f.contains_key("default") {
                        out.push(format!("{at} needs a \"default\" (null is allowed)"));
                    }
                    if !f.get("title").and_then(|t| t.as_str()).is_some_and(|t| !t.trim().is_empty()) {
                        out.push(format!("{at} needs a \"title\" saying what it does"));
                    }
                }
            }
        }
    }
    if let Some(c) = m.get("capabilities") {
        let Some(list) = c.as_array() else {
            out.push("\"capabilities\" must be a list".into());
            return out;
        };
        let named: Vec<(String, Option<String>)> = capabilities_with_why(m);
        if named.len() != list.len() {
            out.push("each capability must be { \"name\": …, \"why\": … }".into());
        }
        for (name, why) in named {
            let known = crate::privileged::NAMES.contains(&name.as_str()) || name.strip_prefix("automation:").is_some_and(|b| !b.is_empty());
            if !known {
                out.push(format!("capability {name:?} isn't one Managr knows ({}, or automation:<bundle id>)", crate::privileged::NAMES.join(", ")));
            }
            if yours && why.is_none() {
                out.push(format!("capability {name:?} needs a \"why\": a sentence saying what the mod does with it (without one, its calls are refused)"));
            }
        }
    }
    // Writing Managr's own settings needs saying so (decision 0043).
    let declared = crate::privileged::declared(!yours, &capabilities_with_why(m));
    for block in m.get("writes").and_then(|w| w.as_array()).into_iter().flatten().filter_map(|b| b.as_str()) {
        if is_managrs_block(block) && !declared.iter().any(|d| d == "managrSettings") {
            out.push(format!("\"writes\" lists {block:?}, which is Managr's own: declare the \"managrSettings\" capability, with a \"why\" (without it, the writes are refused)"));
        }
    }
    out
}

/// Checks a mod folder's mod.json and files without running anything:
/// each problem prefixed with the file it's in (and the line, for JSON that
/// doesn't read). Returns the manifest when it's fine.
pub fn check_files(dir: &std::path::Path, yours: bool) -> Result<serde_json::Value, Vec<String>> {
    let path = dir.join("mod.json");
    let text = std::fs::read_to_string(&path).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let m: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| vec![format!("{}:{}:{}: {e}", path.display(), e.line(), e.column())])?;
    let mut out: Vec<String> = problems(&m, yours).into_iter().map(|p| format!("{}: {p}", path.display())).collect();
    let script = dir.join("main.js");
    let needs_script = stack_of(&m).is_none() && m.get("service").and_then(|s| s.as_bool()) != Some(true);
    if needs_script && !script.is_file() {
        out.push(format!("{}: missing (a mod needs a main.js exporting a View, unless it's a \"stack\")", script.display()));
    }
    if out.is_empty() { Ok(m) } else { Err(out) }
}

/// Whether a settings block is Managr's own: `managr` (the theme), or a
/// built-in mod's (the rail's sections, routes and hide_dock, popovers'
/// routes, the windows mod's pinned apps…), even while a copy of yours
/// overrides it. A mod you add writes one only with the `managrSettings`
/// capability (decision 0043).
pub fn is_managrs_block(block: &str) -> bool {
    block == "managr" || (!block.is_empty() && !block.contains(['/', '.']) && builtin_dir().join(block).join("mod.json").is_file())
}

pub(super) fn may_write(name: &str, block: &str) -> bool {
    manifest(name).get("writes").and_then(|w| w.as_array()).is_some_and(|w| w.iter().any(|b| b.as_str() == Some(block)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hosts_title_reads_as_a_place() {
        assert_eq!(host_phrase("Rail"), "the rail");
        assert_eq!(host_phrase("Popover"), "the popover");
        assert_eq!(host_phrase("Side bar"), "the side bar");
        assert_eq!(host_phrase("Mission Control"), "the Mission Control");
        assert_eq!(host_phrase(""), "the host");
    }

    #[test]
    fn mods_whose_ids_clash_keep_one_and_refuse_the_rest() {
        let all = |l: &[(&str, bool, bool)]| l.iter().map(|(n, b, a)| (n.to_string(), *b, *a)).collect::<Vec<_>>();
        // The one whose name is its id keeps it, whichever sorts first.
        let set = all(&[("a b", false, false), ("a-b", false, false), ("a_b", false, false), ("other", false, false)]);
        assert_eq!(id_clash_among("a-b", &set), None);
        assert_eq!(id_clash_among("a_b", &set).as_deref(), Some("a-b"));
        assert_eq!(id_clash_among("a b", &set).as_deref(), Some("a-b"));
        assert_eq!(id_clash_among("other", &set), None);
        // Without it, the first by name.
        let set = all(&[("a b", false, false), ("a_b", false, false)]);
        assert_eq!(id_clash_among("a b", &set), None);
        assert_eq!(id_clash_among("a_b", &set).as_deref(), Some("a b"));
        // One that has its app already keeps it over a newcomer.
        let set = all(&[("world_clock", false, true), ("world-clock", false, false)]);
        assert_eq!(id_clash_among("world_clock", &set), None);
        assert_eq!(id_clash_among("world-clock", &set).as_deref(), Some("world_clock"));
        // A built-in keeps its id over yours; case counts as the same.
        let set = all(&[("my_clock", true, false), ("my-clock", false, true), ("My-Clock", false, false)]);
        assert_eq!(id_clash_among("my_clock", &set), None);
        assert_eq!(id_clash_among("my-clock", &set).as_deref(), Some("my_clock"));
        assert_eq!(id_clash_among("My-Clock", &set).as_deref(), Some("my_clock"));
        // One not installed yet (managr check) gives way to what is.
        let set = all(&[("world-clock", false, false)]);
        assert_eq!(id_clash_among("world_clock", &set).as_deref(), Some("world-clock"));
        assert_eq!(id_clash_among("world-clock", &set), None);
        assert!(id_clash_message("a_b", "a-b").contains("dev.irrg.managr.tile.a-b"));
    }

    #[test]
    fn the_first_switched_on_provider_wins() {
        let m = |n: &str, p: Option<&str>, on: bool| (n.to_string(), p.map(String::from), on);
        assert_eq!(first_provider("spaces", [m("aerospace", Some("spaces"), false), m("rail", None, true), m("spaces", Some("spaces"), true)]), Some("spaces".into()));
        assert_eq!(first_provider("spaces", [m("spaces", Some("spaces"), false)]), None);
        assert_eq!(first_provider("spaces", [m("a", Some("spaces"), true), m("b", Some("spaces"), true)]), Some("a".into()));
    }

    #[test]
    fn spec_versions_compare() {
        assert_eq!(parse_spec("0.1"), Some((0, 1)));
        assert_eq!(parse_spec("1"), Some((1, 0)));
        assert!(parse_spec("0.7").unwrap() > SPEC);
        assert!(parse_spec("0.5").unwrap() <= SPEC);
        assert_eq!(parse_spec("x"), None);
    }

    #[test]
    fn mod_names_are_plain_folder_names() {
        // An empty name would be the whole mods folder; ".." the folder above.
        for bad in ["", ".", "..", "a/b", "../x"] {
            assert!(plain_name(bad).is_err(), "{bad:?}");
        }
        assert!(plain_name("rail").is_ok());
        assert!(drop_copy("").is_err());
    }

    #[test]
    fn only_untouched_built_ins_are_trusted() {
        assert!(trusted_by("music", false, true));
        // Your copy of a built-in, by the same name: yours.
        assert!(!trusted_by("music", true, true));
        // A mod only you have.
        assert!(!trusted_by("mine", true, false));
        assert!(!trusted_by("nothing", false, false));
        // Preferences never loads your copy.
        assert!(trusted_by(PREFERENCES, true, true));
    }

    /// A temp "home" with world-clock in its mods folder (returned first)
    /// and its helpers in Application Support's Managr folder (second).
    fn removal_fixture(tag: &str) -> (PathBuf, PathBuf) {
        let home = std::env::temp_dir().join(format!("managr-removal-home-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let (mods, support) = (crate::paths::config_in(&home).join("mods"), crate::paths::support_in(&home));
        let app = |dir: &str, name: &str, id: &str| {
            let contents = support.join(dir).join(format!("{name}.app/Contents"));
            std::fs::create_dir_all(&contents).unwrap();
            std::fs::write(contents.join("Info.plist"), format!("<plist><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>")).unwrap();
            std::fs::write(support.join(dir).join(format!("{name}.stamp")), "rt:1").unwrap();
            std::fs::write(support.join(dir).join(format!("{name}.lock")), "").unwrap();
        };
        std::fs::create_dir_all(mods.join("world-clock")).unwrap();
        std::fs::write(mods.join("world-clock/mod.json"), "{}").unwrap();
        app("brokers", "Managr World Clock", "dev.irrg.managr.mod.world-clock");
        app("brokers", "Managr World Clock 2", "dev.irrg.managr.mod.world-clock-2");
        app("Tiles", "world-clock", "dev.irrg.managr.tile.world-clock");
        // Its helper's socket and locks, and another mod's.
        for note in ["world-clock.sock", "world-clock.run.lock", "world-clock.start.lock", "world-clock-2.sock", "world-clock-2.run.lock"] {
            std::fs::write(support.join("brokers").join(note), "").unwrap();
        }
        // Its app in ~/Applications/Managr, as Managr makes one, and one
        // that only says so in its name.
        let apps = home.join("Applications/Managr");
        let spec = crate::tile::spec("world-clock", "World Clock", "dev.irrg.managr.tile.world-clock", None);
        std::fs::create_dir_all(apps.join("World Clock.app/Contents")).unwrap();
        std::fs::write(apps.join("World Clock.app/Contents/Info.plist"), crate::helper_app::info_plist(&spec, std::path::Path::new("/Applications/Managr.app"))).unwrap();
        std::fs::create_dir_all(apps.join("World Clock 2.app/Contents")).unwrap();
        std::fs::write(apps.join("World Clock 2.app/Contents/Info.plist"), "<key>CFBundleIdentifier</key><string>dev.irrg.managr.tile.world-clock</string>").unwrap();
        (mods, support)
    }

    /// The fixture's ~/Applications/Managr (support is in its home).
    fn apps_of(support: &std::path::Path) -> PathBuf {
        support.ancestors().nth(3).unwrap().join("Applications/Managr")
    }

    /// Moves into the fixture's own Trash, noting what went.
    fn fake_trash(support: &std::path::Path, went: &std::cell::RefCell<Vec<PathBuf>>, path: &std::path::Path) -> Result<(), String> {
        let bin = support.join(".Trash");
        std::fs::create_dir_all(&bin).unwrap();
        went.borrow_mut().push(path.to_path_buf());
        std::fs::rename(path, bin.join(format!("{}", went.borrow().len()))).map_err(|e| e.to_string())
    }

    #[test]
    fn remove_trashes_your_mod_and_its_helpers_and_leaves_the_rail() {
        let (mods, support) = removal_fixture("ok");
        crate::settings::scratch(
            "remove-ok",
            r#"{
  // My rail.
  "rail": {
    "items": ["trash", "world-clock"],
    "sections": [{ "apps": ["com.apple.finder", "dev.irrg.managr.tile.world-clock"] }, { "mod": "world-clock" }, { "items": ["world-clock"] }, { "items": ["trash", "world-clock", "preferences"] }, { "mod": "apps", "props": { "apps": ["dev.irrg.managr.tile.world-clock"] } }]
  },
  "world-clock": { "zone": "Asia/Tokyo" }
}
"#,
        );
        let went = std::cell::RefCell::new(Vec::new());
        let trash = |p: &std::path::Path| fake_trash(&support, &went, p);
        let quitted = std::cell::RefCell::new(Vec::new());
        let quit = |n: &str| {
            // Asked before its helper app goes.
            assert!(support.join("brokers/Managr World Clock.app").is_dir());
            quitted.borrow_mut().push(n.to_string());
        };
        remove_mod_in(&mods, &support, &apps_of(&support), "world-clock", &|n| n == "rail", &trash, &quit).unwrap();
        assert_eq!(quitted.into_inner(), vec!["world-clock".to_string()]);
        // Its helper's socket and locks, and its apps' build locks, gone;
        // another mod's kept.
        for gone in ["world-clock.sock", "world-clock.run.lock", "world-clock.start.lock", "Managr World Clock.lock"] {
            assert!(!support.join("brokers").join(gone).exists(), "{gone}");
        }
        assert!(!support.join("Tiles/world-clock.lock").exists());
        for kept in ["world-clock-2.sock", "world-clock-2.run.lock", "Managr World Clock 2.lock"] {
            assert!(support.join("brokers").join(kept).exists(), "{kept}");
        }
        let went = went.into_inner();
        assert_eq!(went[0], mods.join("world-clock"));
        assert!(went.contains(&support.join("brokers/Managr World Clock.app")));
        assert!(went.contains(&support.join("Tiles/world-clock.app")));
        assert!(went.contains(&apps_of(&support).join("World Clock.app")));
        assert_eq!(went.len(), 4, "{went:?}");
        assert!(apps_of(&support).join("World Clock 2.app").is_dir());
        // Another mod's helper, and nothing deleted outright but stamps.
        assert!(support.join("brokers/Managr World Clock 2.app").is_dir());
        assert!(support.join("brokers/Managr World Clock 2.stamp").is_file());
        assert!(!support.join("brokers/Managr World Clock.stamp").exists());
        assert!(!support.join("Tiles/world-clock.stamp").exists());
        // Out of the rail; comments and its own settings kept.
        let text = std::fs::read_to_string(crate::settings::path()).unwrap();
        assert!(text.contains("// My rail."), "{text}");
        assert!(text.contains("Asia/Tokyo"), "{text}");
        assert_eq!(crate::settings::get("rail", "items"), Some(serde_json::json!(["trash"])));
        assert_eq!(
            crate::settings::get("rail", "sections"),
            Some(serde_json::json!([{ "apps": ["com.apple.finder"] }, { "items": ["trash", "preferences"] }, { "mod": "apps", "props": { "apps": [] } }]))
        );
    }

    #[test]
    fn remove_refuses_odd_names_built_ins_and_what_isnt_yours() {
        let (mods, support) = removal_fixture("refuse");
        crate::settings::scratch("remove-refuse", "{ \"rail\": { \"items\": [\"world-clock\"] } }\n");
        let went = std::cell::RefCell::new(Vec::new());
        let trash = |p: &std::path::Path| fake_trash(&support, &went, p);
        let quit = |n: &str| panic!("quit {n}'s helper");
        for bad in ["", ".", "..", "../mods", "a/b", ".hidden", "-x", "World Clock", "clock\n", "ok;rm"] {
            assert!(remove_mod_in(&mods, &support, &apps_of(&support), bad, &|_| false, &trash, &quit).is_err(), "{bad:?}");
        }
        // A built-in's name (your copy is dropped with Use Built-in), Preferences.
        std::fs::create_dir_all(mods.join("rail")).unwrap();
        std::fs::write(mods.join("rail/mod.json"), "{}").unwrap();
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "rail", &|n| n == "rail", &trash, &quit).unwrap_err().contains("Use Built-in"));
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), PREFERENCES, &|_| false, &trash, &quit).is_err());
        // None of that name; a folder without mod.json; a link to a folder.
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "nothing", &|_| false, &trash, &quit).is_err());
        std::fs::create_dir_all(mods.join("notes")).unwrap();
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "notes", &|_| false, &trash, &quit).is_err());
        std::os::unix::fs::symlink(mods.join("world-clock"), mods.join("linked")).unwrap();
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "linked", &|_| false, &trash, &quit).is_err());
        assert!(went.borrow().is_empty());
        // The Trash refusing the folder: nothing else is touched.
        let refuse = |_: &std::path::Path| Err("no Trash".to_string());
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "world-clock", &|_| false, &refuse, &quit).is_err());
        assert!(mods.join("world-clock/mod.json").is_file());
        assert!(support.join("Tiles/world-clock.app").is_dir());
        assert_eq!(crate::settings::get("rail", "items"), Some(serde_json::json!(["world-clock"])));
    }

    #[test]
    fn nothing_in_your_folder_is_built_in() {
        let home = std::env::temp_dir().join(format!("managr-builtin-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let home = { std::fs::create_dir_all(&home).unwrap(); home.canonicalize().unwrap() };
        let mk = |p: &str| std::fs::create_dir_all(home.join(p)).unwrap();
        // An app's own built-ins, and a repo's.
        mk("Applications/Managr.app/Contents/Resources/mods");
        mk("src/managr/mods");
        mk("src/managr/app/target/release");
        let app_exe = home.join("Applications/Managr.app/Contents/MacOS/managr");
        assert_eq!(builtin_beside(Some(&app_exe), &home), Some(home.join("Applications/Managr.app/Contents/Resources/mods")));
        assert_eq!(builtin_beside(Some(&home.join("src/managr/app/target/release/managr")), &home), Some(home.join("src/managr/mods")));
        // ~/.config/managr has a mods/; with an app/ beside it, or a copy of
        // Managr.app in it, it still isn't where built-ins come from.
        mk(".config/managr/mods/rail");
        mk(".config/managr/app/target/release");
        mk(".config/managr/mods/x/Managr.app/Contents/Resources/mods");
        assert_eq!(builtin_beside(Some(&home.join(".config/managr/app/target/release/managr")), &home), None);
        assert_eq!(builtin_beside(Some(&home.join(".config/managr/mods/x/Managr.app/Contents/MacOS/managr")), &home), None);
        // Nor when ~/.config/managr is a link to a folder elsewhere.
        let linked = std::env::temp_dir().join(format!("managr-builtin-linked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&linked);
        std::fs::create_dir_all(linked.join("dots/managr/app/target/release")).unwrap();
        std::fs::create_dir_all(linked.join("dots/managr/mods")).unwrap();
        std::fs::create_dir_all(linked.join(".config")).unwrap();
        std::os::unix::fs::symlink(linked.join("dots/managr"), linked.join(".config/managr")).unwrap();
        let real = linked.canonicalize().unwrap();
        assert_eq!(builtin_beside(Some(&real.join("dots/managr/app/target/release/managr")), &linked), None);
        assert_eq!(builtin_beside(None, &home), None);
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&linked);
    }

    #[test]
    fn remove_refuses_a_linked_mods_folder() {
        let (mods, support) = removal_fixture("linked-mods");
        let elsewhere = support.join("elsewhere");
        std::fs::rename(&mods, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &mods).unwrap();
        let went = std::cell::RefCell::new(Vec::new());
        let trash = |p: &std::path::Path| fake_trash(&support, &went, p);
        let quit = |n: &str| panic!("quit {n}'s helper");
        assert!(remove_mod_in(&mods, &support, &apps_of(&support), "world-clock", &|_| false, &trash, &quit).is_err());
        assert!(went.borrow().is_empty() && elsewhere.join("world-clock/mod.json").is_file());
    }

    #[test]
    fn a_helper_uses_the_built_ins_of_the_managr_it_names() {
        assert_eq!(managr_named(Some("/Applications/Managr.app".into())), Some(PathBuf::from("/Applications/Managr.app")));
        for bad in ["", "Managr.app", "/Applications/../tmp/Managr.app", "/tmp/mods", "/Applications/Managr"] {
            assert_eq!(managr_named(Some(bad.into())), None, "{bad:?}");
        }
        assert_eq!(managr_named(None), None);
        // A test isn't a helper.
        assert_eq!(helpers_managr(), None);
    }

    #[test]
    fn capabilities_read_from_mod_json() {
        let m = serde_json::json!({ "capabilities": ["calendar", 3, "automation:com.apple.Music"] });
        assert_eq!(capabilities_of(&m), vec!["calendar".to_string(), "automation:com.apple.Music".into()]);
        assert!(capabilities_of(&serde_json::json!({})).is_empty());
        let m = serde_json::json!({ "capabilities": ["calendar", { "name": "screenRecording", "why": "Shows windows" }, { "name": "x", "why": " " }, { "why": "no name" }] });
        assert_eq!(capabilities_with_why(&m), vec![("calendar".into(), None), ("screenRecording".into(), Some("Shows windows".into())), ("x".into(), None)]);
    }

    fn good() -> serde_json::Value {
        serde_json::json!({ "spec": "0.6", "title": "Clock", "icon": "timer" })
    }

    fn one_problem(m: serde_json::Value, yours: bool, says: &str) {
        let p = problems(&m, yours);
        assert!(p.len() == 1 && p[0].contains(says), "{m}: {p:?}");
    }

    #[test]
    fn a_plain_mod_json_is_fine() {
        assert_eq!(problems(&good(), true), Vec::<String>::new());
        let mut m = good();
        m["launch"] = true.into();
        m["tile"] = serde_json::json!({ "width": 300, "height": 400 });
        m["settings"] = serde_json::json!({ "seconds": { "type": "boolean", "default": false, "title": "Show seconds" } });
        m["capabilities"] = serde_json::json!([{ "name": "calendar", "why": "Shows your next meeting." }]);
        assert_eq!(problems(&m, true), Vec::<String>::new());
    }

    #[test]
    fn mod_json_problems_name_the_field() {
        let with = |k: &str, v: serde_json::Value| {
            let mut m = good();
            m[k] = v;
            m
        };
        let without = |k: &str| {
            let mut m = good();
            m.as_object_mut().unwrap().remove(k);
            m
        };
        one_problem(without("spec"), true, "\"spec\" is missing");
        one_problem(with("spec", "9.0".into()), true, "newer than");
        one_problem(with("spec", 0.6.into()), true, "must be a string");
        one_problem(without("title"), true, "\"title\" is missing");
        one_problem(with("icon", "not-an-icon-at-all".into()), true, "isn't a Lucide icon");
        one_problem(with("lauch", true.into()), true, "\"lauch\" isn't a mod.json field");
        one_problem(with("launch", "yes".into()), true, "\"launch\" must be true or false");
        one_problem(with("popOut", "no".into()), true, "\"popOut\" must be true or false");
        one_problem(with("provides", "weather".into()), true, "\"provides\" must be one of");
        one_problem(with("tile", serde_json::json!({ "width": 10 })), true, "\"tile\"");
        one_problem(with("length", 0.into()), true, "\"length\" must be a positive number");
        one_problem(with("length", "80".into()), true, "\"length\" must be a positive number");
        assert_eq!(problems(&with("length", 80.into()), true), Vec::<String>::new());
        one_problem(with("settings", serde_json::json!({ "n": { "type": "number", "default": 1, "title": "N", "needs": "wifi" } })), true, "\"needs\" must be");
        one_problem(with("settings", serde_json::json!({ "n": { "type": "number", "default": 1, "title": "N", "needs": "n" } })), true, "\"needs\" must be");
        assert!(problems(&with("settings", serde_json::json!({ "on": { "type": "boolean", "default": false, "title": "On" }, "n": { "type": "number", "default": 1, "title": "N", "needs": "on" } })), true).is_empty());
        assert!(problems(&with("settings", serde_json::json!({ "n": { "type": "number", "default": 1, "title": "N", "needs": "spaces" } })), true).is_empty());
        one_problem(with("description", serde_json::json!("two\nlines")), true, "\"description\" must be one line");
        assert!(problems(&with("description", serde_json::json!("Today's date and next event")), true).is_empty());
        one_problem(with("stack", serde_json::json!([])), true, "\"stack\"");
        one_problem(with("writes", "windows".into()), true, "\"writes\"");
        one_problem(with("settings", serde_json::json!({ "n": { "type": "number", "title": "N" } })), true, "needs a \"default\"");
        one_problem(with("settings", serde_json::json!({ "n": { "type": "choice", "default": "a", "title": "N" } })), true, "needs \"options\"");
        one_problem(with("settings", serde_json::json!({ "n": { "type": "colour", "default": 1, "title": "N" } })), true, "needs a \"type\"");
        one_problem(with("capabilities", serde_json::json!("calendar")), true, "must be a list");
        one_problem(with("capabilities", serde_json::json!([{ "name": "teleport", "why": "x" }])), true, "isn't one Managr knows");
    }

    #[test]
    fn names_from_mods_are_never_paths() {
        for ok in ["rail", "my-mod", "a_b", "Wifi2"] {
            assert!(mod_name_ok(ok), "{ok}");
        }
        for bad in ["", "..", "../rail", "a/b", ".x", "herdr:asks", " rail"] {
            assert!(!mod_name_ok(bad) && !exists(bad), "{bad}");
        }
    }

    #[test]
    fn writing_managrs_own_settings_needs_its_capability() {
        assert!(is_managrs_block("managr") && is_managrs_block("rail") && is_managrs_block("popover") && is_managrs_block("windows"));
        assert!(!is_managrs_block("my-weather") && !is_managrs_block("") && !is_managrs_block("../rail") && !is_managrs_block("rail/x"));
        let writes = |caps: serde_json::Value| serde_json::json!({ "spec": "0.6", "title": "T", "icon": "box", "writes": ["rail", "my-other"], "capabilities": caps });
        let bad = problems(&writes(serde_json::json!([])), true);
        assert!(bad.iter().any(|p| p.contains("\"rail\"") && p.contains("managrSettings")), "{bad:?}");
        assert!(!bad.iter().any(|p| p.contains("my-other")), "another mod of yours: writes is enough");
        let bare = problems(&writes(serde_json::json!(["managrSettings"])), true);
        assert!(bare.iter().any(|p| p.contains("managrSettings")), "yours need a why: {bare:?}");
        assert!(problems(&writes(serde_json::json!([{ "name": "managrSettings", "why": "Keeps your apps." }])), true).is_empty());
    }

    #[test]
    fn your_capabilities_need_a_why() {
        let mut m = good();
        m["capabilities"] = serde_json::json!(["calendar"]);
        one_problem(m.clone(), true, "needs a \"why\"");
        // Built in: a bare string is accepted.
        assert_eq!(problems(&m, false), Vec::<String>::new());
        m["capabilities"] = serde_json::json!([{ "name": "automation:com.apple.Music", "why": " " }]);
        one_problem(m, true, "needs a \"why\"");
    }

    #[test]
    fn every_built_in_mod_json_passes() {
        for entry in std::fs::read_dir(builtin_dir()).unwrap().flatten() {
            let dir = entry.path();
            if dir.join("mod.json").is_file() {
                check_files(&dir, false).unwrap_or_else(|p| panic!("{p:?}"));
            }
        }
    }

    #[test]
    fn stacks_list_their_plugins() {
        let m = serde_json::json!({"title": "Panel", "stack": ["titlebar", "music", "herdr:asks"]});
        assert_eq!(stack_of(&m), Some(vec!["titlebar".to_string(), "music".into(), "herdr:asks".into()]));
        assert_eq!(stack_of(&serde_json::json!({"title": "Music"})), None);
        assert_eq!(stack_of(&serde_json::json!({"stack": []})), None);
    }
}
