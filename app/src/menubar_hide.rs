//! Hiding menu bar items while the Menu Bar band is in the rail
//! (`hide_in_menu_bar` in the menubar mod's settings: off, kept or all), so
//! they show in the rail instead. It flips macOS's own switches: System
//! Settings › Menu Bar › Allow in the Menu Bar for apps (Control Center's
//! `trackedApplications` list, in a protected group container: you choose
//! that file once in an Open panel, menubar_access.rs), and the Menu Bar Controls
//! checkboxes for Apple's items (keys in `com.apple.controlcenter`, current
//! host: 8 hides). Each switch's old value is saved in state.json first and
//! put back when the setting goes off, the band leaves the rail, or Managr
//! quits; killed or crashed, the next launch puts it back.
//!
//! The writes run in Managr, for the menubar mod (which must declare
//! `menuBarHiding`). The format and keys are adapted from Chest (MIT, see
//! NOTICE).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::msg_send;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SAVED: &str = "menubar_saved";
/// The mod hiding is for.
const MOD: &str = "menubar";
/// A Menu Bar Controls checkbox's value that hides its item.
pub const HIDDEN: i64 = 8;
/// The bit that shows an item in the menu bar. Measured values: 2 shown,
/// 8 hidden, 18 shown (16 is another bit, kept as it is).
const SHOWN: i64 = 2;

/// Whether a checkbox value hides its item (the 8 bit; unset shows).
fn is_hidden(value: Option<i64>) -> bool {
    value.is_some_and(|v| v & HIDDEN != 0)
}

/// A value with the show bit swapped for the hide bit, other bits kept.
fn hide_value(value: Option<i64>) -> i64 {
    (value.unwrap_or(0) & !SHOWN) | HIDDEN
}

/// A value with the hide bit swapped for the show bit, other bits kept.
fn show_value(value: Option<i64>) -> i64 {
    (value.unwrap_or(0) & !HIDDEN) | SHOWN
}

/// Apple's items with a checkbox: (menu extra id, key in com.apple.controlcenter).
/// Measured by Chest on macOS 27.0.1. The clock and Control Center have none.
const SYSTEM: &[(&str, &str)] = &[
    ("com.apple.menuextra.wifi", "WiFi"),
    ("com.apple.menuextra.bluetooth", "Bluetooth"),
    ("com.apple.menuextra.airdrop", "AirDrop"),
    ("com.apple.menuextra.focusmode", "FocusModes"),
    ("com.apple.menuextra.screen-mirroring", "ScreenMirroring"),
    ("com.apple.menuextra.display", "Display"),
    ("com.apple.menuextra.sound", "Sound"),
    ("com.apple.menuextra.now-playing", "NowPlaying"),
    ("com.apple.menuextra.user", "UserSwitcher"),
    ("com.apple.menuextra.timer", "Timer"),
    ("com.apple.menuextra.TimeMachine", "TimeMachine"),
    ("com.apple.menuextra.vpn", "VPN"),
    // Measured on macOS 27.3: 8 when you turn Battery off.
    ("com.apple.menuextra.battery", "Battery"),
    // Measured on macOS 27.3: Siri's checkbox, 2 shown. Its icon ignores
    // it there, so StatusMenuVisible is switched too (see SIRI_MENU).
    ("com.apple.menuextra.siri", "Siri"),
    ("com.apple.menuextra.siri", SIRI_MENU),
];

/// Stands for StatusMenuVisible in com.apple.Siri (any host, a bool),
/// which governs Siri's icon on macOS 27.3. Read as 2 (true) or 8
/// (false) so it hides, saves and restores like a checkbox.
const SIRI_MENU: &str = "Siri.StatusMenuVisible";

/// Where a checkbox key lives: (domain, key, current host only).
fn locate(key: &str) -> (&'static str, &str, bool) {
    if key == SIRI_MENU { ("com.apple.Siri", "StatusMenuVisible", false) } else { (CONTROL_CENTER, key, true) }
}

/// The checkbox keys of one of Apple's items, by its menu extra id.
pub fn system_keys(id: &str) -> Vec<&'static str> {
    SYSTEM.iter().filter(|(i, _)| *i == id).map(|(_, k)| *k).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Kept,
    All,
}

// ---- What to switch (pure, tested) ----

/// An app's entry in the allow list: the app System Settings shows, and
/// the other bundles whose items it switches (helpers inside it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppSwitch {
    pub bundle: String,
    pub allowed: bool,
    /// The entry's isAllowed as stored (None: no key, which means allowed).
    #[serde(default)]
    pub raw: Option<bool>,
    #[serde(default)]
    pub items: Vec<String>,
}

/// One of Apple's checkboxes: its key and value (None: unset, the default).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemSwitch {
    pub id: String,
    pub key: String,
    pub value: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Switches {
    pub apps: Vec<AppSwitch>,
    pub system: Vec<SystemSwitch>,
    /// A peek has an item shown for a moment: no changes now.
    #[serde(default)]
    pub peeking: bool,
    /// Running helpers and login items inside another app: their bundle
    /// id → the containing app's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outer: BTreeMap<String, String>,
}

/// What Managr changed, as it was before: per app, its isAllowed (None:
/// no key); per checkbox key, its value (None: it was unset). Managr's own
/// write for each is the hidden value (false, HIDDEN).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub apps: BTreeMap<String, Option<bool>>,
    #[serde(default)]
    pub system: BTreeMap<String, Option<i64>>,
    /// Switches you changed after Managr hid them: left alone until
    /// hiding stops or they're no longer wanted.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub yours_apps: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub yours_system: BTreeSet<String>,
}

impl Saved {
    /// Nothing to put back.
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.system.is_empty()
    }
}

/// Writes for the helper: apps' isAllowed (None removes the key), keys to
/// set (None removes the key).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Writes {
    pub apps: BTreeMap<String, Option<bool>>,
    pub system: BTreeMap<String, Option<i64>>,
}



#[derive(Debug, PartialEq)]
pub struct Plan {
    pub writes: Writes,
    /// Saved before writing: the old saves plus what's about to change.
    pub saving: Saved,
    /// Saved once the writes are done: without what was put back.
    pub after: Saved,
}

/// Never hidden: Managr's own item (its menu has Quit).
fn ours(bundle: &str) -> bool {
    bundle.starts_with("dev.irrg.managr")
}

/// The app entries that switch `bundle`'s items: its own, else those
/// listing it as one of their items (a helper inside an app).
fn entries_for<'a>(bundle: &str, apps: &'a [AppSwitch]) -> Vec<&'a AppSwitch> {
    let own: Vec<_> = apps.iter().filter(|a| a.bundle == bundle).collect();
    if own.is_empty() { apps.iter().filter(|a| a.items.iter().any(|i| i == bundle)).collect() } else { own }
}

/// The entries for an item's bundle, trying in turn: its own or one
/// listing it; the app it's inside (`outer`, a login item or helper).
/// Empty when neither fits (the report says "no Allow entry found"): an
/// id that merely extends another's isn't enough.
pub fn resolve<'a>(bundle: &str, outer: &BTreeMap<String, String>, apps: &'a [AppSwitch]) -> Vec<&'a AppSwitch> {
    let direct = entries_for(bundle, apps);
    if !direct.is_empty() {
        return direct;
    }
    outer.get(bundle).map(|o| entries_for(o, apps)).unwrap_or_default()
}

/// The containing app of a bundle at `path`: the first `.app` in it, when
/// the bundle is inside one ("/A.app/Contents/Library/LoginItems/B.app").
pub fn outer_path(path: &str) -> Option<&str> {
    let path = path.trim_end_matches('/');
    let end = path.find(".app/")? + ".app".len();
    Some(&path[..end])
}

/// What should be hidden: (app bundles, checkbox keys). `keep` holds the
/// band's entries ("bundle" or "bundle|identifier|n").
pub fn wanted(mode: Mode, keep: &[String], sw: &Switches) -> (Vec<String>, Vec<String>) {
    let mut apps: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    match mode {
        Mode::Off => {}
        Mode::All => {
            apps = sw.apps.iter().filter(|a| !ours(&a.bundle) && !a.items.iter().any(|i| ours(i))).map(|a| a.bundle.clone()).collect();
            keys = sw.system.iter().map(|s| s.key.clone()).collect();
        }
        Mode::Kept => {
            for entry in keep {
                let bundle = entry.split('|').next().unwrap_or_default();
                if bundle.is_empty() || ours(bundle) {
                    continue;
                }
                let mine: Vec<_> = sw.system.iter().filter(|s| s.id == bundle).collect();
                if !mine.is_empty() {
                    keys.extend(mine.iter().map(|s| s.key.clone()));
                    continue;
                }
                for a in resolve(bundle, &sw.outer, &sw.apps) {
                    if !a.items.iter().any(|i| ours(i)) {
                        apps.push(a.bundle.clone());
                    }
                }
            }
        }
    }
    apps.sort();
    apps.dedup();
    keys.sort();
    keys.dedup();
    (apps, keys)
}

/// How to get from the switches as they are to `mode`: hide what's wanted
/// and shown (saving what it was, unless saved already), and put back what
/// Managr hid that's no longer wanted. A switch you had off yourself is
/// left alone and never saved, so it stays off.
pub fn plan(mode: Mode, keep: &[String], sw: &Switches, saved: &Saved) -> Plan {
    let (apps, keys) = wanted(mode, keep, sw);
    let mut writes = Writes::default();
    let mut saving = saved.clone();
    // A saved switch shown again was turned on by you (Managr only writes
    // hides, and peeks are skipped): yours from now on, and not saved, so
    // it isn't hidden again. Still hidden with other bits (macOS may
    // rewrite 8 as 24) is still Managr's hide, the original kept.
    for a in &sw.apps {
        if saving.apps.contains_key(&a.bundle) && a.allowed {
            saving.apps.remove(&a.bundle);
            saving.yours_apps.insert(a.bundle.clone());
        }
    }
    for s in &sw.system {
        if saving.system.contains_key(&s.key) && !is_hidden(s.value) {
            saving.system.remove(&s.key);
            saving.yours_system.insert(s.key.clone());
        }
    }
    for a in sw.apps.iter().filter(|a| apps.contains(&a.bundle) && !saving.yours_apps.contains(&a.bundle)) {
        if a.allowed {
            saving.apps.entry(a.bundle.clone()).or_insert(a.raw);
            writes.apps.insert(a.bundle.clone(), Some(false));
        }
    }
    for s in sw.system.iter().filter(|s| keys.contains(&s.key) && !saving.yours_system.contains(&s.key)) {
        if !is_hidden(s.value) {
            saving.system.entry(s.key.clone()).or_insert(s.value);
            writes.system.insert(s.key.clone(), Some(hide_value(s.value)));
        }
    }
    let mut after = saving.clone();
    for (bundle, was) in &saving.apps {
        if !apps.contains(bundle) {
            writes.apps.insert(bundle.clone(), *was);
            after.apps.remove(bundle);
        }
    }
    for (key, was) in &saving.system {
        if !keys.contains(key) {
            writes.system.insert(key.clone(), *was);
            after.system.remove(key);
        }
    }
    // Yours only while still wanted hidden: off or narrowed, forgotten.
    after.yours_apps.retain(|b| apps.contains(b));
    after.yours_system.retain(|k| keys.contains(k));
    Plan { writes, saving, after }
}

/// What a pass did for each item it meant to hide, for the log: by item
/// bundle (or checkbox key), a short outcome. `drawn` holds the bundles
/// of items drawn in the menu bar now; in all mode they're what's meant.
pub fn report(mode: Mode, keep: &[String], drawn: &[String], sw: &Switches, plan: &Plan) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let meant: Vec<String> = match mode {
        Mode::Off => return out,
        Mode::Kept => keep.iter().map(|e| e.split('|').next().unwrap_or_default().to_string()).collect(),
        Mode::All => drawn.to_vec(),
    };
    let (_, keys) = wanted(mode, keep, sw);
    for bundle in meant {
        if bundle.is_empty() || ours(&bundle) {
            continue;
        }
        if let Some(s) = sw.system.iter().find(|s| s.id == bundle) {
            if !keys.contains(&s.key) {
                continue;
            }
            let what = if plan.after.yours_system.contains(&s.key) {
                "left shown: your choice"
            } else if plan.writes.system.get(&s.key).is_some_and(|v| is_hidden(*v)) {
                "hid"
            } else if is_hidden(s.value) {
                "already hidden"
            } else {
                "not hidden"
            };
            out.insert(bundle, format!("{what} (checkbox {})", s.key));
            continue;
        }
        // Apple's items without a checkbox (the clock, Control Center).
        if bundle.starts_with("com.apple.menuextra.") {
            continue;
        }
        let entries = resolve(&bundle, &sw.outer, &sw.apps);
        if entries.is_empty() {
            let inside = sw.outer.get(&bundle).map(|o| format!(", inside {o}")).unwrap_or_default();
            out.insert(bundle.clone(), format!("no Allow entry found for {bundle}{inside}"));
            continue;
        }
        let what: Vec<String> = entries
            .iter()
            .map(|a| {
                let w = if a.items.iter().any(|i| ours(i)) {
                    "left shown: it holds Managr's item"
                } else if plan.after.yours_apps.contains(&a.bundle) {
                    "left shown: your choice"
                } else if plan.writes.apps.get(&a.bundle) == Some(&Some(false)) {
                    "hid"
                } else if !a.allowed {
                    // Drawn anyway in all mode: the entry isn't this item's.
                    if mode == Mode::All { "entry already off, item still drawn" } else { "already hidden" }
                } else {
                    "not hidden"
                };
                format!("{w} (entry {})", a.bundle)
            })
            .collect();
        out.insert(bundle, what.join("; "));
    }
    out
}

/// Entries Managr turned off whose items are still drawn (all mode): apps
/// that only drop their item after a restart. Entries you turned off, and
/// ones turned off this pass, don't count.
pub fn still_drawn(mode: Mode, drawn: &[String], sw: &Switches, plan: &Plan) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if mode != Mode::All {
        return out;
    }
    for bundle in drawn {
        if bundle.is_empty() || ours(bundle) || bundle.starts_with("com.apple.menuextra.") {
            continue;
        }
        for a in resolve(bundle, &sw.outer, &sw.apps) {
            let managrs = plan.after.apps.contains_key(&a.bundle) && !plan.after.yours_apps.contains(&a.bundle);
            if !a.allowed && managrs && !plan.writes.apps.contains_key(&a.bundle) && !a.items.iter().any(|i| ours(i)) {
                out.insert(a.bundle.clone());
            }
        }
    }
    out
}

/// Passes in a row each entry was seen still drawn; one missing pass
/// starts it over.
pub fn count_passes(last: &BTreeMap<String, u32>, now: &BTreeSet<String>) -> BTreeMap<String, u32> {
    now.iter().map(|b| (b.clone(), last.get(b).copied().unwrap_or(0) + 1)).collect()
}

/// Passes in a row before an app counts as needing a restart.
const RESTART_AFTER: u32 = 2;

/// Entries still drawn, by passes in a row.
static STUCK: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

fn note_stuck(now: &BTreeSet<String>) {
    let mut stuck = STUCK.lock().unwrap_or_else(|e| e.into_inner());
    *stuck = count_passes(&stuck, now);
}

/// Apps that hide their item only after they restart.
pub fn restart_list() -> Vec<String> {
    STUCK.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(_, n)| **n >= RESTART_AFTER).map(|(b, _)| b.clone()).collect()
}

/// Quits an app on the restart list politely and opens it again once it
/// has quit (up to 10 s). Never forces: an app that stays (asking to
/// save, say) is left alone.
pub fn restart_app(bundle: &str) -> Result<(), String> {
    if !restart_list().iter().any(|b| b == bundle) {
        return Err(format!("{bundle} isn't waiting for a restart"));
    }
    let name = crate::pin::app_name(bundle).unwrap_or_else(|| bundle.to_string());
    crate::pin::app_command(bundle, crate::pin::AppCommand::Quit);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while crate::pin::is_running(bundle) {
        if std::time::Instant::now() >= until {
            return Err(format!("{name} didn't quit (it may be asking something), so Managr left it alone."));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    STUCK.lock().unwrap_or_else(|e| e.into_inner()).remove(bundle);
    let opened = std::process::Command::new("open").args(["-g", "-b", bundle]).status().map_err(|e| e.to_string())?;
    if !opened.success() {
        return Err(format!("{name} quit but didn't open again"));
    }
    Ok(())
}

/// Logs the outcomes that changed since the last pass, to stderr.
fn log_changes(now: BTreeMap<String, String>) {
    static LAST: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    for (k, v) in &now {
        if last.get(k) != Some(v) {
            eprintln!("menubar_hide: {k}: {v}");
        }
    }
    *last = now;
}

// ---- In Managr: when to hide ----

static QUITTING: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<Option<Value>> = Mutex::new(None);
/// Something is saved to put back (so the refresh keeps running).
static PENDING: AtomicBool = AtomicBool::new(false);
/// Managr couldn't open the file last time: refresh less often.
static NO_ACCESS: AtomicBool = AtomicBool::new(false);
/// A refresh is running (on a thread of its own).
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Seconds between refreshes: every 30 s while something is hidden or
/// wanted hidden, every 5 min while Managr can't open the file.
pub fn refresh_every(no_access: bool) -> u64 {
    if no_access { 300 } else { 30 }
}

/// Whether the 30 s refresh is due: something is wanted hidden or still
/// saved to put back, and the interval has passed.
pub fn due(mode: Mode, since: Option<std::time::Instant>) -> bool {
    let active = mode != Mode::Off || PENDING.load(Ordering::SeqCst);
    active && since.is_none_or(|t| t.elapsed().as_secs() >= refresh_every(NO_ACCESS.load(Ordering::SeqCst)))
}

/// The file was chosen in the Open panel: check again at the next
/// refresh rather than in 5 min.
pub fn access_asked() {
    NO_ACCESS.store(false, Ordering::SeqCst);
}

/// Starts a refresh on a thread of its own, unless one is running (then
/// false, and the caller tries again later).
pub fn start(mode: Mode, keep: Vec<String>) -> bool {
    if RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return false;
    }
    std::thread::spawn(move || {
        let _ = apply(mode, &keep);
        RUNNING.store(false, Ordering::SeqCst);
    });
    true
}

/// Whether the Menu Bar mod's band shows: as the bar (`place` "bar", the
/// default) while the mod is switched on, or in the rail (`place` "rail")
/// while it's in the rail's items and the rail shows.
pub fn band_shows(place: Option<&str>, enabled: bool, in_rail: bool, rail_hidden: bool) -> bool {
    match place {
        Some("rail") => in_rail && !rail_hidden,
        _ => enabled,
    }
}

/// The setting, and the band's kept items, when hiding is wanted now: the
/// band shows (the bar, or in the rail), and the setting isn't off.
pub fn wanted_now() -> (Mode, Vec<String>) {
    if !crate::menubar_items::supported() {
        return (Mode::Off, Vec::new());
    }
    let rail = |k: &str| crate::settings::get("rail", k);
    let in_rail = rail("items").and_then(|v| v.as_array().cloned()).is_some_and(|l| l.iter().any(|i| i.as_str() == Some(MOD)));
    let rail_hidden = rail("hidden").and_then(|v| v.as_bool()).unwrap_or(false);
    let place = crate::settings::get(MOD, "place");
    let shows = band_shows(place.as_ref().and_then(|v| v.as_str()), crate::mods::is_enabled(MOD), in_rail, rail_hidden);
    let mode = match crate::settings::get(MOD, "hide_in_menu_bar").as_ref().and_then(|v| v.as_str()).unwrap_or("all") {
        "off" => Mode::Off,
        "kept" => Mode::Kept,
        _ => Mode::All,
    };
    let keep: Vec<String> = crate::settings::get(MOD, "keep")
        .and_then(|v| v.as_array().cloned())
        .map(|l| l.iter().filter_map(|s| s.as_str().map(String::from)).collect())
        .unwrap_or_else(|| ["com.apple.menuextra.battery", "com.apple.menuextra.wifi", "com.apple.menuextra.clock"].map(String::from).to_vec());
    // Only for the built-in menubar mod (not a copy of yours), declaring it.
    let declared = crate::mods::is_trusted(MOD) && crate::mods::capabilities(MOD).iter().any(|c| c == "menuBarHiding");
    if !shows || !declared { (Mode::Off, keep) } else { (mode, keep) }
}

/// For the band: what's hidden and why not, as `menuBarHiding()` gives it.
pub fn status() -> Value {
    let saved = load();
    let mut v = STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| json!({}));
    let mut hidden: Vec<String> = saved.apps.keys().cloned().collect();
    hidden.extend(SYSTEM.iter().filter(|(_, k)| saved.system.contains_key(*k)).map(|(i, _)| i.to_string()));
    v["hidden"] = json!(hidden);
    let restart: Vec<Value> = restart_list()
        .into_iter()
        .map(|b| json!({ "name": crate::pin::app_name(&b).unwrap_or_else(|| b.clone()), "bundle": b }))
        .collect();
    v["restart"] = json!(restart);
    v
}

fn set_status(error: Option<String>) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(json!({ "error": error }));
}

/// A saved block that's there but won't read: hands off entirely, so
/// already hidden values are never saved as your originals.
fn unreadable() -> bool {
    crate::state::get(SAVED).is_some_and(|v| !v.is_null() && serde_json::from_value::<Saved>(v).is_err())
}

fn load() -> Saved {
    crate::state::get(SAVED).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

fn store(saved: &Saved) -> Result<(), String> {
    let empty = saved.is_empty() && saved.yours_apps.is_empty() && saved.yours_system.is_empty();
    crate::state::try_set(SAVED, if empty { Value::Null } else { serde_json::to_value(saved).unwrap_or(Value::Null) })?;
    PENDING.store(!saved.is_empty(), Ordering::SeqCst);
    Ok(())
}

/// Only the writes that put back what `saved` holds: what's left to do
/// when a new save didn't land.
fn restores_only(writes: &Writes, saved: &Saved) -> Writes {
    Writes {
        apps: writes.apps.iter().filter(|(k, _)| saved.apps.contains_key(*k)).map(|(k, v)| (k.clone(), *v)).collect(),
        system: writes.system.iter().filter(|(k, _)| saved.system.contains_key(*k)).map(|(k, v)| (k.clone(), *v)).collect(),
    }
}

/// Managr is quitting: everything back, and nothing hidden again. A
/// failure gets one more short try; still failing, the save stays for the
/// next launch.
pub fn restore_for_quit() {
    QUITTING.store(true, Ordering::SeqCst);
    let short = Some(std::time::Duration::from_secs(3));
    if apply_with(Mode::Off, &[], short).is_err() {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = apply_with(Mode::Off, &[], short);
    }
}

/// Brings the switches to `mode`. One at a time; once quitting, only a
/// restore. Nothing starts the helper while nothing is hidden or wanted
/// hidden.
pub fn apply(mode: Mode, keep: &[String]) -> Result<(), String> {
    apply_with(mode, keep, None)
}

fn apply_with(mode: Mode, keep: &[String], timeout: Option<std::time::Duration>) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    // With a timeout (quitting), not stuck behind a running refresh.
    let _one = match timeout {
        None => ONE.lock().unwrap_or_else(|e| e.into_inner()),
        Some(t) => {
            let until = std::time::Instant::now() + t;
            loop {
                match ONE.try_lock() {
                    Ok(g) => break g,
                    Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                    Err(_) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(50)),
                    Err(_) => return Err("busy".into()),
                }
            }
        }
    };
    // Quitting, or state.json read from its last good copy (a save
    // wouldn't land): only restores.
    if unreadable() {
        set_status(Some("Managr's saved menu bar values can't be read, so it changes nothing".into()));
        eprintln!("menubar_hide: saved values unreadable; leaving the menu bar alone");
        return Err("saved values unreadable".into());
    }
    let mode = if QUITTING.load(Ordering::SeqCst) || !crate::state::healthy() { Mode::Off } else { mode };
    let saved = load();
    PENDING.store(!saved.is_empty(), Ordering::SeqCst);
    if mode != Mode::All {
        note_stuck(&BTreeSet::new());
    }
    if mode == Mode::Off && saved.is_empty() {
        // Hiding stopped: your marks are forgotten too.
        if !saved.yours_apps.is_empty() || !saved.yours_system.is_empty() {
            let _ = store(&Saved::default());
        }
        set_status(None);
        return Ok(());
    }
    let failed = |e: String| {
        NO_ACCESS.store(e == NEEDS_FILE, Ordering::SeqCst);
        set_status(Some(e.clone()));
        Err(e)
    };
    let sw = match switches().and_then(|v| serde_json::from_value::<Switches>(v).map_err(|e| e.to_string())) {
        Ok(sw) => sw,
        Err(e) => return failed(e),
    };
    NO_ACCESS.store(false, Ordering::SeqCst);
    // A peek has an item shown for a moment: not the user's change, and
    // not to be hidden under it. Next time.
    if sw.peeking {
        return Ok(());
    }
    let p = plan(mode, keep, &sw, &saved);
    let drawn = if mode == Mode::All { crate::menubar_items::drawn_bundles() } else { Vec::new() };
    let outcomes = report(mode, keep, &drawn, &sw, &p);
    note_stuck(&still_drawn(mode, &drawn, &sw, &p));
    if p.writes == Writes::default() {
        log_changes(outcomes);
        let _ = store(&p.after);
        set_status(None);
        return Ok(());
    }
    // Saved before anything changes, so a crash can't lose it. If the save
    // didn't land, nothing new is hidden: only what's saved goes back.
    let mut writes = p.writes.clone();
    if let Err(e) = store(&p.saving) {
        writes = restores_only(&writes, &saved);
        if writes == Writes::default() {
            return failed(format!("cannot save to state.json: {e}"));
        }
    }
    match switch(&serde_json::to_value(&writes).unwrap_or_default()) {
        Ok(_) => {
            log_changes(outcomes);
            let _ = store(&p.after);
            set_status(None);
            Ok(())
        }
        Err(e) => {
            log_changes(outcomes.into_iter().map(|(k, v)| (k, if v.starts_with("hid ") { format!("write failed: {e} ({v})") } else { v })).collect());
            failed(e)
        }
    }
}

// ---- The switches themselves ----

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFPreferencesCurrentUser: *const c_void;
    static kCFPreferencesAnyHost: *const c_void;
    static kCFPreferencesCurrentHost: *const c_void;
    fn CFPreferencesCopyValue(key: *const c_void, app: *const c_void, user: *const c_void, host: *const c_void) -> *const c_void;
    fn CFPreferencesSetValue(key: *const c_void, value: *const c_void, app: *const c_void, user: *const c_void, host: *const c_void);
    fn CFPreferencesSynchronize(app: *const c_void, user: *const c_void, host: *const c_void) -> bool;
    fn CFRelease(object: *const c_void);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut AnyObject;
}

const LIST_KEY: &str = "trackedApplications";
const CONTROL_CENTER: &str = "com.apple.controlcenter";

pub fn allow_list_file() -> String {
    format!("{}/Library/Group Containers/group.com.apple.controlcenter/Library/Preferences/group.com.apple.controlcenter.plist", std::env::var("HOME").unwrap_or_default())
}

/// An absolute path as the domain makes CFPreferences use that file; the
/// write still goes through cfprefsd, which tells MenuBarAgent.
fn allow_list_domain() -> String {
    allow_list_file().trim_end_matches(".plist").to_string()
}

/// Whether this process can open the allow list (chosen in the Open panel).
pub fn access() -> bool {
    let Ok(path) = std::ffi::CString::new(allow_list_file()) else { return false };
    let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDONLY) };
    if fd >= 0 {
        unsafe { libc::close(fd) };
    }
    fd >= 0
}

/// Why hiding can't work yet; the band shows it.
pub const NEEDS_FILE: &str = "Allow the menu bar's settings file in Managr Preferences › Permissions, to hide menu bar items";

fn need_access() -> Result<(), String> {
    if access() {
        return Ok(());
    }
    Err(NEEDS_FILE.into())
}

fn ns(s: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(s)
}

fn ptr(s: &NSString) -> *const c_void {
    s as *const NSString as *const c_void
}

unsafe fn text(o: *mut AnyObject) -> Option<String> {
    if o.is_null() {
        return None;
    }
    let is: bool = unsafe { msg_send![o, isKindOfClass: objc2::class!(NSString)] };
    is.then(|| unsafe { &*(o as *const NSString) }.to_string())
}

unsafe fn get(dict: *mut AnyObject, key: &str) -> *mut AnyObject {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let is: bool = unsafe { msg_send![dict, isKindOfClass: objc2::class!(NSDictionary)] };
    if !is {
        return std::ptr::null_mut();
    }
    let k = ns(key);
    unsafe { msg_send![dict, objectForKey: &*k] }
}

/// A key's bundle id: {bundle: {_0: "…"}}.
unsafe fn bundle_of(key: *mut AnyObject) -> Option<String> {
    unsafe { text(get(get(key, "bundle"), "_0")) }
}

/// The allow list, as mutable containers (autoreleased; call inside a pool).
unsafe fn load_list() -> Option<*mut AnyObject> {
    let domain = ns(&allow_list_domain());
    let key = ns(LIST_KEY);
    unsafe {
        CFPreferencesSynchronize(ptr(&domain), kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
        let data = CFPreferencesCopyValue(ptr(&key), ptr(&domain), kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
        if data.is_null() {
            return None;
        }
        let data = data as *mut AnyObject;
        let is: bool = msg_send![data, isKindOfClass: objc2::class!(NSData)];
        let list: *mut AnyObject = if is {
            // NSPropertyListMutableContainers
            msg_send![objc2::class!(NSPropertyListSerialization), propertyListWithData: data, options: 1usize, format: std::ptr::null_mut::<usize>(), error: std::ptr::null_mut::<*mut AnyObject>()]
        } else {
            std::ptr::null_mut()
        };
        CFRelease(data as *const c_void);
        let ok = !list.is_null() && msg_send![list, isKindOfClass: objc2::class!(NSMutableArray)];
        ok.then_some(list)
    }
}

/// A peek is running in this process.
static PEEKING: AtomicBool = AtomicBool::new(false);

unsafe fn store_list(list: *mut AnyObject) -> Result<(), String> {
    let domain = ns(&allow_list_domain());
    let key = ns(LIST_KEY);
    unsafe {
        // NSPropertyListBinaryFormat_v1_0
        let data: *mut AnyObject = msg_send![objc2::class!(NSPropertyListSerialization), dataWithPropertyList: list, format: 200usize, options: 0usize, error: std::ptr::null_mut::<*mut AnyObject>()];
        if data.is_null() {
            return Err("cannot write the menu bar's allow list".into());
        }
        CFPreferencesSetValue(ptr(&key), data as *const c_void, ptr(&domain), kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
        CFPreferencesSynchronize(ptr(&domain), kCFPreferencesCurrentUser, kCFPreferencesAnyHost);
    }
    Ok(())
}

/// The list alternates keys and entries; calls `f(bundle, entry)` per pair.
unsafe fn each_entry(list: *mut AnyObject, mut f: impl FnMut(String, *mut AnyObject)) {
    let n: usize = unsafe { msg_send![list, count] };
    let mut i = 0;
    while i + 1 < n {
        unsafe {
            let key: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let entry: *mut AnyObject = msg_send![list, objectAtIndex: i + 1];
            if let Some(bundle) = bundle_of(key) {
                f(bundle, entry);
            }
        }
        i += 2;
    }
}

fn app_switches() -> Vec<AppSwitch> {
    autoreleasepool(|_| unsafe {
        let Some(list) = load_list() else { return Vec::new() };
        let mut out = Vec::new();
        each_entry(list, |bundle, entry| {
            let raw = get(entry, "isAllowed");
            let raw = (!raw.is_null()).then(|| { let b: bool = msg_send![raw, boolValue]; b });
            let allowed = raw.unwrap_or(true);
            let mut items = Vec::new();
            let locations = get(entry, "menuItemLocations");
            if !locations.is_null() {
                let n: usize = msg_send![locations, count];
                for i in 0..n {
                    let l: *mut AnyObject = msg_send![locations, objectAtIndex: i];
                    if let Some(b) = bundle_of(l) {
                        items.push(b);
                    }
                }
            }
            out.push(AppSwitch { bundle, allowed, raw, items });
        });
        out
    })
}

fn system_value(key: &str) -> Option<i64> {
    let (d, key, current) = locate(key);
    let bool_key = d != CONTROL_CENTER;
    autoreleasepool(|_| unsafe {
        let domain = ns(d);
        let k = ns(key);
        let host = if current { kCFPreferencesCurrentHost } else { kCFPreferencesAnyHost };
        CFPreferencesSynchronize(ptr(&domain), kCFPreferencesCurrentUser, host);
        let v = CFPreferencesCopyValue(ptr(&k), ptr(&domain), kCFPreferencesCurrentUser, host);
        if v.is_null() {
            return None;
        }
        let o = v as *mut AnyObject;
        let is: bool = msg_send![o, isKindOfClass: objc2::class!(NSNumber)];
        let n = if is { let n: i64 = msg_send![o, longLongValue]; Some(n) } else { None };
        CFRelease(v);
        if bool_key { n.map(from_bool) } else { n }
    })
}

/// A bool switch as a checkbox value: true 2 (shown), false 8 (hidden).
fn from_bool(n: i64) -> i64 {
    if n != 0 { SHOWN } else { HIDDEN }
}

/// A checkbox value as a bool switch: shown unless the hide bit is set.
fn to_bool(v: i64) -> bool {
    v & HIDDEN == 0
}

pub fn set_system(key: &str, value: Option<i64>) {
    let (d, key, current) = locate(key);
    let bool_key = d != CONTROL_CENTER;
    autoreleasepool(|_| unsafe {
        let domain = ns(d);
        let k = ns(key);
        let host = if current { kCFPreferencesCurrentHost } else { kCFPreferencesAnyHost };
        let v: *mut AnyObject = match value {
            Some(n) if bool_key => msg_send![objc2::class!(NSNumber), numberWithBool: to_bool(n)],
            Some(n) => msg_send![objc2::class!(NSNumber), numberWithLongLong: n],
            None => std::ptr::null_mut(),
        };
        CFPreferencesSetValue(ptr(&k), v as *const c_void, ptr(&domain), kCFPreferencesCurrentUser, host);
        CFPreferencesSynchronize(ptr(&domain), kCFPreferencesCurrentUser, host);
    })
}

/// Every switch as it is. Fails until the file is chosen.
pub fn switches() -> Result<Value, String> {
    need_access()?;
    let system = SYSTEM.iter().map(|(id, key)| SystemSwitch { id: id.to_string(), key: key.to_string(), value: system_value(key) }).collect();
    serde_json::to_value(Switches { apps: app_switches(), system, peeking: PEEKING.load(Ordering::SeqCst), outer: outers() }).map_err(|e| e.to_string())
}

/// Running apps inside another app: bundle id → the containing app's.
fn outers() -> BTreeMap<String, String> {
    autoreleasepool(|_| unsafe {
        let mut out = BTreeMap::new();
        let ws: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let apps: *mut AnyObject = msg_send![ws, runningApplications];
        let n: usize = msg_send![apps, count];
        for i in 0..n {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            let url: *mut AnyObject = msg_send![app, bundleURL];
            let Some(id) = text(msg_send![app, bundleIdentifier]) else { continue };
            if url.is_null() {
                continue;
            }
            let Some(path) = text(msg_send![url, path]) else { continue };
            let Some(outer) = outer_path(&path) else { continue };
            let bundle: *mut AnyObject = msg_send![objc2::class!(NSBundle), bundleWithPath: &*ns(outer)];
            if bundle.is_null() {
                continue;
            }
            if let Some(o) = text(msg_send![bundle, bundleIdentifier]).filter(|o| *o != id) {
                out.insert(id, o);
            }
        }
        out
    })
}

/// Does the writes. The list is read again
/// just before writing and only the named entries' `isAllowed` changes,
/// so changes made since Managr last read it are kept. Only entries
/// MenuBarAgent made are changed; it ignores entries made by others.
pub fn switch(writes: &Value) -> Result<Value, String> {
    need_access()?;
    if PEEKING.load(Ordering::SeqCst) {
        return Err("an item is being shown for a moment; try again".into());
    }
    let w: Writes = serde_json::from_value(writes.clone()).map_err(|e| e.to_string())?;
    if !w.apps.is_empty() {
        autoreleasepool(|_| unsafe {
            let list = load_list().ok_or("cannot read the menu bar's allow list")?;
            let mut changed = false;
            each_entry(list, |bundle, entry| {
                let Some(&allow) = w.apps.get(&bundle) else { return };
                let is: bool = msg_send![entry, isKindOfClass: objc2::class!(NSMutableDictionary)];
                if !is {
                    return;
                }
                let k = ns("isAllowed");
                match allow {
                    Some(allow) => {
                        let v: *mut AnyObject = msg_send![objc2::class!(NSNumber), numberWithBool: allow];
                        let _: () = msg_send![entry, setObject: v, forKey: &*k];
                    }
                    // It had no key: removed again, not written as true.
                    None => {
                        let _: () = msg_send![entry, removeObjectForKey: &*k];
                    }
                }
                changed = true;
            });
            if changed { store_list(list) } else { Ok(()) }
        })?;
    }
    for (key, value) in &w.system {
        set_system(key, *value);
    }
    Ok(Value::Null)
}

/// Not-allowed apps' bundles, and those of their items: their items are
/// still in Accessibility, under each app's extras menu bar.
pub fn hidden_bundles() -> Vec<String> {
    if !access() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for a in app_switches().into_iter().filter(|a| !a.allowed) {
        out.push(a.bundle);
        out.extend(a.items);
    }
    out.sort();
    out.dedup();
    out
}

/// Whether one of Apple's items is hidden by its checkbox now.
pub fn system_hidden(id: &str) -> bool {
    system_keys(id).first().is_some_and(|k| is_hidden(system_value(k)))
}

/// Whether a menu or popover hangs from the menu bar now: a window at a
/// menu-ish level whose top edge is just under the bar.
fn menu_open() -> bool {
    autoreleasepool(|_| unsafe {
        // kCGWindowListOptionOnScreenOnly
        let list = CGWindowListCopyWindowInfo(1, 0);
        if list.is_null() {
            return false;
        }
        let arr = list;
        let n: usize = msg_send![arr, count];
        let own = std::process::id() as i64;
        let mut found = false;
        for i in 0..n {
            let w: *mut AnyObject = msg_send![arr, objectAtIndex: i];
            let num = |o: *mut AnyObject| -> f64 { if o.is_null() { 0.0 } else { msg_send![o, doubleValue] } };
            let layer = num(get(w, "kCGWindowLayer"));
            let pid = num(get(w, "kCGWindowOwnerPID")) as i64;
            let bounds = get(w, "kCGWindowBounds");
            let (y, h) = (num(get(bounds, "Y")), num(get(bounds, "Height")));
            // NSStatusWindowLevel (25) to NSPopUpMenuWindowLevel (101).
            if pid != own && (20.0..=101.0).contains(&layer) && (18.0..=50.0).contains(&y) && h > 4.0 {
                found = true;
                break;
            }
        }
        CFRelease(list as *const c_void);
        found
    })
}

/// Opens one of Apple's hidden items for a moment: its checkbox on, a
/// click on it once it's drawn, and off again once its menu closes.
/// Runs on a thread of its own; true if it started.
pub fn peek(id: &str) -> bool {
    let keys = system_keys(id);
    let Some(first) = keys.first() else { return false };
    if !is_hidden(system_value(first)) {
        return false;
    }
    // Every switch for the item, each put back as it was.
    let before: Vec<_> = keys.iter().map(|k| (*k, system_value(k))).collect();
    if PEEKING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let id = id.to_string();
    std::thread::spawn(move || {
        for (k, v) in &before {
            set_system(k, Some(show_value(*v)));
        }
        let wait = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
        let mut clicked = false;
        for _ in 0..30 {
            wait(100);
            if crate::menubar_items::click_bundle(&id) {
                clicked = true;
                break;
            }
        }
        if clicked {
            // Up to 2 s for its menu to show, then until it closes (2 min at most).
            let mut shown = false;
            for _ in 0..20 {
                wait(100);
                if menu_open() {
                    shown = true;
                    break;
                }
            }
            if shown {
                for _ in 0..600 {
                    wait(200);
                    if !menu_open() {
                        break;
                    }
                }
            }
        }
        // Back exactly as it was (Managr's writes wait for the peek).
        for (k, v) in &before {
            set_system(k, *v);
        }
        PEEKING.store(false, Ordering::SeqCst);
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sw() -> Switches {
        let app = |b: &str, allowed: bool, items: &[&str]| AppSwitch { bundle: b.into(), allowed, raw: (!allowed).then_some(false), items: items.iter().map(|s| s.to_string()).collect() };
        let sys = |id: &str, key: &str, value: Option<i64>| SystemSwitch { id: id.into(), key: key.into(), value };
        Switches {
            apps: vec![
                app("com.a", true, &["com.a"]),
                app("com.b", true, &["com.b.helper"]),
                app("com.off", false, &[]),
                app("dev.irrg.managr", true, &["dev.irrg.managr"]),
            ],
            system: vec![sys("com.apple.menuextra.wifi", "WiFi", None), sys("com.apple.menuextra.sound", "Sound", Some(18)), sys("com.apple.menuextra.vpn", "VPN", Some(8))],
            peeking: false,
            outer: BTreeMap::new(),
        }
    }

    #[test]
    fn the_band_shows_as_the_bar_or_in_the_rail() {
        // The bar (the default): while the mod is on, whatever the rail does.
        assert!(band_shows(None, true, false, true));
        assert!(band_shows(Some("bar"), true, false, false));
        assert!(!band_shows(Some("bar"), false, true, false));
        // In the rail: only in its items, while it shows.
        assert!(band_shows(Some("rail"), true, true, false));
        assert!(!band_shows(Some("rail"), true, false, false));
        assert!(!band_shows(Some("rail"), true, true, true));
    }

    #[test]
    fn still_drawn_counts_only_entries_managr_turned_off() {
        let mut p = plan(Mode::All, &[], &sw(), &Saved::default());
        p.writes = Writes::default();
        // com.off: not Managr's, so not listed.
        assert!(still_drawn(Mode::All, &keep(&["com.off"]), &sw(), &p).is_empty());
        p.after.apps.insert("com.off".into(), Some(true));
        assert_eq!(still_drawn(Mode::All, &keep(&["com.off"]), &sw(), &p).into_iter().collect::<Vec<_>>(), ["com.off"]);
        assert!(still_drawn(Mode::Kept, &keep(&["com.off"]), &sw(), &p).is_empty());
        // Yours, or just turned off this pass: not listed.
        p.after.yours_apps.insert("com.off".into());
        assert!(still_drawn(Mode::All, &keep(&["com.off"]), &sw(), &p).is_empty());
        p.after.yours_apps.clear();
        p.writes.apps.insert("com.off".into(), Some(false));
        assert!(still_drawn(Mode::All, &keep(&["com.off"]), &sw(), &p).is_empty());
    }

    #[test]
    fn passes_count_in_a_row() {
        let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let one = count_passes(&BTreeMap::new(), &set(&["a", "b"]));
        let two = count_passes(&one, &set(&["a"]));
        assert_eq!(two.get("a"), Some(&2));
        assert_eq!(two.get("b"), None);
        assert_eq!(count_passes(&two, &set(&["b"])).get("b"), Some(&1));
    }

    fn keep(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn all_hides_every_app_and_checkbox_but_managr() {
        let (apps, keys) = wanted(Mode::All, &[], &sw());
        assert_eq!(apps, ["com.a", "com.b", "com.off"]);
        assert_eq!(keys, ["Sound", "VPN", "WiFi"]);
    }

    #[test]
    fn kept_hides_what_the_band_keeps() {
        let k = keep(&["com.apple.menuextra.wifi", "com.b.helper|x|0", "com.apple.menuextra.clock", "dev.irrg.managr", "com.none"]);
        let (apps, keys) = wanted(Mode::Kept, &k, &sw());
        // A helper goes by the app listing it; the clock has no switch.
        assert_eq!(apps, ["com.b"]);
        assert_eq!(keys, ["WiFi"]);
        assert_eq!(wanted(Mode::Off, &k, &sw()), (vec![], vec![]));
    }

    #[test]
    fn hiding_saves_what_it_changes_and_leaves_your_own_alone() {
        let p = plan(Mode::All, &[], &sw(), &Saved::default());
        assert_eq!(p.writes.apps, BTreeMap::from([("com.a".into(), Some(false)), ("com.b".into(), Some(false))]));
        assert_eq!(p.writes.system, BTreeMap::from([("Sound".into(), Some(24)), ("WiFi".into(), Some(8))]));
        // com.off and VPN were off already: not saved, so they stay off.
        // The apps had no isAllowed key: saved as none.
        assert_eq!(p.saving.apps, BTreeMap::from([("com.a".into(), None), ("com.b".into(), None)]));
        assert_eq!(p.saving.system, BTreeMap::from([("Sound".into(), Some(18)), ("WiFi".into(), None)]));
        assert_eq!(p.after, p.saving);
    }

    #[test]
    fn restoring_puts_back_exactly_what_was_saved() {
        let mut now = sw();
        for a in &mut now.apps {
            if a.bundle != "dev.irrg.managr" {
                a.allowed = false;
            }
        }
        for s in &mut now.system {
            s.value = Some(8);
        }
        let saved = Saved {
            apps: BTreeMap::from([("com.a".into(), Some(true)), ("com.b".into(), None)]),
            system: BTreeMap::from([("Sound".into(), Some(18)), ("WiFi".into(), None)]),
            ..Default::default()
        };
        let p = plan(Mode::Off, &[], &now, &saved);
        // com.b had no key: the key is removed, not written as true.
        assert_eq!(p.writes.apps, saved.apps);
        // WiFi was unset: the key is removed, not written.
        assert_eq!(p.writes.system, saved.system);
        assert_eq!(p.saving, saved);
        assert!(p.after.is_empty());
    }

    #[test]
    fn a_saved_value_survives_rehiding() {
        // WiFi hidden by Managr but not saved yet as hidden (no write in
        // between): hidden again, the save untouched. Shown values mean
        // you (peeks are skipped before planning: Switches.peeking).
        let saved = Saved { system: BTreeMap::from([("WiFi".into(), None)]), ..Default::default() };
        let mut now = sw();
        now.system[0].value = Some(8);
        let p = plan(Mode::Kept, &keep(&["com.apple.menuextra.wifi"]), &now, &saved);
        assert!(p.writes.system.is_empty());
        assert_eq!(p.after.system, BTreeMap::from([("WiFi".into(), None)]));
    }

    #[test]
    fn narrowing_puts_back_only_what_left() {
        let saved = Saved {
            apps: BTreeMap::from([("com.a".into(), Some(true))]),
            system: BTreeMap::from([("WiFi".into(), None)]),
            ..Default::default()
        };
        let mut now = sw();
        now.apps[0].allowed = false;
        now.system[0].value = Some(8);
        let p = plan(Mode::Kept, &keep(&["com.apple.menuextra.wifi"]), &now, &saved);
        assert_eq!(p.writes.apps, BTreeMap::from([("com.a".into(), Some(true))]));
        assert!(p.writes.system.is_empty());
        assert!(p.after.apps.is_empty());
        assert_eq!(p.after.system, saved.system);
    }

    #[test]
    fn what_you_turn_on_stays_on() {
        // Managr hid com.a and WiFi; you turned both back on.
        let saved = Saved {
            apps: BTreeMap::from([("com.a".into(), None)]),
            system: BTreeMap::from([("WiFi".into(), None)]),
            ..Default::default()
        };
        let now = sw();
        let p = plan(Mode::All, &[], &now, &saved);
        assert!(!p.writes.apps.contains_key("com.a"));
        assert!(!p.writes.system.contains_key("WiFi"));
        assert!(!p.after.apps.contains_key("com.a"));
        assert!(!p.after.system.contains_key("WiFi"));
        assert!(p.after.yours_apps.contains("com.a"));
        assert!(p.after.yours_system.contains("WiFi"));
        // Next refresh: still left alone.
        let p2 = plan(Mode::All, &[], &now, &p.after);
        assert!(!p2.writes.apps.contains_key("com.a"));
        assert!(!p2.writes.system.contains_key("WiFi"));
        // Hiding off: forgotten, so it's Managr's again next time.
        let p3 = plan(Mode::Off, &[], &now, &p.after);
        assert!(p3.after.yours_apps.is_empty() && p3.after.yours_system.is_empty());
    }

    #[test]
    fn hidden_goes_by_the_bit() {
        // Managr hid Sound (was 18) and macOS rewrote it as 24: still
        // Managr's hide, the original kept for the restore.
        let saved = Saved { system: BTreeMap::from([("Sound".into(), Some(18))]), ..Default::default() };
        let mut now = sw();
        now.system[1].value = Some(24);
        let p = plan(Mode::All, &[], &now, &saved);
        assert!(!p.writes.system.contains_key("Sound"));
        assert_eq!(p.after.system.get("Sound"), Some(&Some(18)));
        assert!(p.after.yours_system.is_empty());
        let back = plan(Mode::Off, &[], &now, &p.after);
        assert_eq!(back.writes.system.get("Sound"), Some(&Some(18)));
    }

    #[test]
    fn bits_other_than_show_and_hide_are_kept() {
        assert_eq!(hide_value(Some(18)), 24);
        assert_eq!(hide_value(None), 8);
        assert_eq!(show_value(Some(24)), 18);
        assert_eq!(show_value(Some(8)), 2);
        assert!(is_hidden(Some(24)) && !is_hidden(Some(18)) && !is_hidden(None));
    }

    #[test]
    fn an_unsaved_hide_writes_only_restores() {
        let saved = Saved { system: BTreeMap::from([("WiFi".into(), None)]), ..Default::default() };
        let w = Writes { apps: BTreeMap::from([("com.a".into(), Some(false))]), system: BTreeMap::from([("WiFi".into(), None), ("Sound".into(), Some(24))]) };
        let r = restores_only(&w, &saved);
        assert!(r.apps.is_empty());
        assert_eq!(r.system, BTreeMap::from([("WiFi".into(), None)]));
    }

    #[test]
    fn helpers_resolve_to_the_app_they_belong_to() {
        let mut s = sw();
        s.apps.push(AppSwitch { bundle: "com.devon-technologies.think".into(), allowed: true, ..Default::default() });
        s.outer.insert("com.login.item".into(), "com.a".into());
        let by = |b: &str| resolve(b, &s.outer, &s.apps).iter().map(|a| a.bundle.clone()).collect::<Vec<_>>();
        assert_eq!(by("com.login.item"), ["com.a"]);
        // A longer id alone isn't the app's: only one inside it is.
        assert_eq!(by("com.b.helper"), ["com.b"]);
        assert!(by("com.devon-technologies.think.mcp-server").is_empty());
        s.outer.insert("com.devon-technologies.think.mcp-server".into(), "com.devon-technologies.think".into());
        let by = |b: &str| resolve(b, &s.outer, &s.apps).iter().map(|a| a.bundle.clone()).collect::<Vec<_>>();
        assert_eq!(by("com.devon-technologies.think.mcp-server"), ["com.devon-technologies.think"]);
        assert!(by("com.devon-technologies.thinker").is_empty());
        assert_eq!(outer_path("/Applications/DEVONthink.app/Contents/Library/LoginItems/DEVONthink MCP.app"), Some("/Applications/DEVONthink.app"));
        assert_eq!(outer_path("/Applications/DEVONthink.app"), None);
        assert_eq!(outer_path("/Applications/DEVONthink.app/"), None);
    }

    #[test]
    fn the_report_says_what_happened_to_each_item() {
        let s = sw();
        let p = plan(Mode::All, &[], &s, &Saved::default());
        let r = report(Mode::All, &[], &keep(&["com.a", "com.off", "com.nobody", "dev.irrg.managr", "com.apple.menuextra.wifi", "com.apple.menuextra.clock"]), &s, &p);
        assert_eq!(r.get("com.a").map(String::as_str), Some("hid (entry com.a)"));
        assert_eq!(r.get("com.off").map(String::as_str), Some("entry already off, item still drawn (entry com.off)"));
        assert_eq!(r.get("com.nobody").map(String::as_str), Some("no Allow entry found for com.nobody"));
        assert_eq!(r.get("com.apple.menuextra.wifi").map(String::as_str), Some("hid (checkbox WiFi)"));
        assert!(!r.contains_key("dev.irrg.managr") && !r.contains_key("com.apple.menuextra.clock"));
        assert!(report(Mode::Off, &[], &keep(&["com.a"]), &s, &p).is_empty());
    }

    #[test]
    fn refresh_backs_off_without_access() {
        assert_eq!(refresh_every(false), 30);
        assert!(refresh_every(true) >= 180);
    }

    #[test]
    fn saved_reads_back() {
        let s = Saved { apps: BTreeMap::from([("a".into(), Some(true))]), system: BTreeMap::from([("WiFi".into(), None), ("Sound".into(), Some(18))]), ..Default::default() };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(serde_json::from_value::<Saved>(v).unwrap(), s);
        // Saves from before (plain bools) still read.
        let old: Saved = serde_json::from_value(json!({ "apps": { "a": true }, "system": {} })).unwrap();
        assert_eq!(old.apps, BTreeMap::from([("a".into(), Some(true))]));
        assert_eq!(system_keys("com.apple.menuextra.wifi"), vec!["WiFi"]);
        assert_eq!(system_keys("com.apple.menuextra.battery"), vec!["Battery"]);
        assert!(system_keys("com.apple.menuextra.clock").is_empty());
    }

    #[test]
    fn siri_hides_by_both_switches_and_restores_each() {
        assert_eq!(system_keys("com.apple.menuextra.siri"), vec!["Siri", SIRI_MENU]);
        let sw = Switches {
            system: vec![
                SystemSwitch { id: "com.apple.menuextra.siri".into(), key: "Siri".into(), value: Some(2) },
                SystemSwitch { id: "com.apple.menuextra.siri".into(), key: SIRI_MENU.into(), value: None },
            ],
            ..Default::default()
        };
        let p = plan(Mode::Kept, &keep(&["com.apple.menuextra.siri"]), &sw, &Saved::default());
        assert_eq!(p.writes.system.get(SIRI_MENU), Some(&Some(HIDDEN)));
        assert_eq!(p.saving.system.get(SIRI_MENU), Some(&None));
        // Off again, both hidden now: absent stays absent.
        let mut hid = sw.clone();
        for s in &mut hid.system {
            s.value = Some(HIDDEN);
        }
        let back = plan(Mode::Off, &[], &hid, &p.saving);
        assert_eq!(back.writes.system.get(SIRI_MENU), Some(&None));
        assert_eq!(back.writes.system.get("Siri"), Some(&Some(2)));
    }

    #[test]
    fn bool_switches_map_to_checkbox_values() {
        assert_eq!(from_bool(1), SHOWN);
        assert_eq!(from_bool(0), HIDDEN);
        assert!(!to_bool(hide_value(Some(from_bool(1)))));
        assert!(to_bool(show_value(Some(from_bool(0)))));
    }
}
