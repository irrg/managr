//! What Managr is allowed to do, checked without asking: for the
//! Preferences window's Permissions section. Nothing here shows a prompt.
//! Built-in mods use Managr's permissions; each is listed with the mods
//! that use it (their `capabilities`). Preferences runs as an app of its
//! own, whose permissions aren't Managr's: Managr checks its own and
//! leaves them in a file it reads.

use objc2::msg_send;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Allowed,
    Denied,
    /// macOS hasn't asked yet; it will the first time Managr needs it.
    NotAsked,
    /// Automation: the app isn't running, so macOS can't say.
    Unknown,
    /// Window access on macOS 27.3 and later: allowed for some apps only
    /// (Choose Apps), not all of them.
    Partial,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Allowed => "Allowed",
            Status::Denied => "Not allowed",
            Status::NotAsked => "Not asked yet",
            Status::Unknown => "Open the app to check",
            Status::Partial => "Only some apps",
        }
    }
}

/// One permission: what it's for, its status, and the System Settings page
/// that changes it.
#[derive(Clone, Debug)]
pub struct Permission {
    /// What it's known by: accessibility, screenRecording, calendar,
    /// location or automation:<bundle id>.
    pub key: String,
    pub title: String,
    pub why: String,
    /// What happens if you say no.
    pub if_not: String,
    pub status: Status,
    pub settings_url: String,
}

impl Status {
    pub fn key(self) -> &'static str {
        match self {
            Status::Allowed => "allowed",
            Status::Denied => "denied",
            Status::NotAsked => "not_asked",
            Status::Unknown => "unknown",
            Status::Partial => "partial",
        }
    }

    fn from_key(k: &str) -> Status {
        match k {
            "allowed" => Status::Allowed,
            "denied" => Status::Denied,
            "not_asked" => Status::NotAsked,
            "partial" => Status::Partial,
            _ => Status::Unknown,
        }
    }
}

fn file(launch: bool) -> std::path::PathBuf {
    crate::mods::support().join(if launch { "permissions-at-launch.json" } else { "permissions.json" })
}


/// A mod's helper app's permissions (this process's): only what macOS has
/// decided, allowed or not, so a mod lists only what it has asked for.
pub fn decided() -> Vec<serde_json::Value> {
    all()
        .into_iter()
        .filter(|p| p.key != "accessibility" && matches!(p.status, Status::Allowed | Status::Denied))
        .map(|p| serde_json::json!({ "title": p.title, "why": p.why, "status": p.status.key(), "label": p.status.label(), "settingsUrl": p.settings_url }))
        .collect()
}

/// Managr's permissions, checked now, left for Preferences (`launch`: as
/// they were when Managr started, for "relaunch to apply").
pub fn publish(launch: bool) {
    let list: Vec<serde_json::Value> = all()
        .into_iter()
        .map(|p| serde_json::json!({ "key": p.key, "title": p.title, "why": p.why, "if_not": p.if_not, "status": p.status.key(), "settings_url": p.settings_url }))
        .collect();
    let _ = std::fs::create_dir_all(crate::mods::support());
    let _ = crate::settings::write_atomic(&file(launch), &serde_json::Value::Array(list).to_string());
}

/// Managr's permissions as it last left them (`launch`: at its start).
pub fn published(launch: bool) -> Vec<Permission> {
    let text = std::fs::read_to_string(file(launch)).unwrap_or_default();
    let list: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_default();
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    list.iter()
        .map(|v| Permission {
            key: s(v, "key"),
            title: s(v, "title"),
            why: s(v, "why"),
            if_not: s(v, "if_not"),
            status: Status::from_key(&s(v, "status")),
            settings_url: s(v, "settings_url"),
        })
        .collect()
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFTypeRef) -> bool;
    // Since 10.9, so it may be linked as it is. The 27.3 ones may not:
    // they're looked up (`trust_targets`).
    static kAXTrustedCheckOptionPrompt: CFTypeRef;
    fn AEDeterminePermissionToAutomateTarget(target: *const std::ffi::c_void, class: u32, id: u32, ask: bool) -> i32;
    fn AECreateDesc(kind: u32, data: *const std::ffi::c_void, size: isize, out: *mut AEDesc) -> i16;
    fn AEDisposeDesc(desc: *mut AEDesc) -> i16;
}

#[repr(C)]
struct AEDesc {
    kind: u32,
    data: *mut std::ffi::c_void,
}

const TYPE_APPLICATION_BUNDLE_ID: u32 = u32::from_be_bytes(*b"bund");
const TYPE_WILDCARD: u32 = u32::from_be_bytes(*b"****");

type CFTypeRef = *const std::ffi::c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: CFTypeRef;
    static kCFBooleanFalse: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    fn CFDictionaryCreate(alloc: CFTypeRef, keys: *const CFTypeRef, values: *const CFTypeRef, n: isize, kcb: *const u8, vcb: *const u8) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
}

/// The 27.3 constants for asking about all apps (MAN-31):
/// `kAXTrustedCheckOptionTargetBundleIdentifier` and
/// `kAXTrustedCheckTargetAllApplications`, both or neither. Looked up at
/// run time: linked by name, Managr wouldn't launch on 26 or 27.0–27.2,
/// which don't have them. `lookup` finds a symbol's address.
fn trust_targets_with(lookup: impl Fn(&std::ffi::CStr) -> *const std::ffi::c_void) -> Option<(CFTypeRef, CFTypeRef)> {
    let value = |name: &std::ffi::CStr| {
        let at = lookup(name);
        // The symbol is the variable; the string is what it holds.
        let s = if at.is_null() { std::ptr::null() } else { unsafe { *(at as *const CFTypeRef) } };
        (!s.is_null()).then_some(s)
    };
    Some((value(c"kAXTrustedCheckOptionTargetBundleIdentifier")?, value(c"kAXTrustedCheckTargetAllApplications")?))
}

/// The 27.3 constants on this Mac, or None before 27.3.
fn trust_targets() -> Option<(CFTypeRef, CFTypeRef)> {
    trust_targets_with(|name| unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) as *const std::ffi::c_void })
}

/// `AXIsProcessTrustedWithOptions` with the prompt option, and the
/// all-applications target when macOS has one.
fn trusted_with(prompt: bool, targets: Option<(CFTypeRef, CFTypeRef)>) -> bool {
    unsafe {
        let mut keys = vec![kAXTrustedCheckOptionPrompt];
        let mut values = vec![if prompt { kCFBooleanTrue } else { kCFBooleanFalse }];
        if let Some((target, all)) = targets {
            keys.push(target);
            values.push(all);
        }
        let options = CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), values.as_ptr(), keys.len() as isize, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        if options.is_null() {
            return AXIsProcessTrusted();
        }
        let trusted = AXIsProcessTrustedWithOptions(options);
        CFRelease(options);
        trusted
    }
}

/// Window access, from the plain check and (on 27.3 and later) the
/// all-applications one: not trusted at all is Denied; trusted for all
/// apps, or on a macOS where it's all or nothing (`all` None), Allowed;
/// trusted for some apps only, Partial.
fn accessibility_from(trusted: bool, all: Option<bool>) -> Status {
    match (trusted, all) {
        (false, _) => Status::Denied,
        (true, Some(false)) => Status::Partial,
        (true, _) => Status::Allowed,
    }
}

/// Whether Managr may read other apps' windows, checked now (macOS says
/// not to keep the answer: it can change at any time). Never asks.
pub fn accessibility() -> Status {
    let trusted = unsafe { AXIsProcessTrusted() };
    if !trusted {
        return Status::Denied;
    }
    accessibility_from(true, trust_targets().map(|t| trusted_with(false, Some(t))))
}

/// Whether macOS has the 27.3 way of granting window access (added by
/// hand, all apps or some): the symbols, not the version, decide.
pub fn accessibility_by_hand() -> bool {
    trust_targets().is_some()
}

/// Asks macOS about window access with its prompt, once per run: on 27.3
/// and later for all apps, which puts Managr under + › Recently Requested
/// (it shows no alert there); before, macOS's own alert. Then opens the
/// System Settings page. Again later (Open Again), only the page opens.
pub fn ask_accessibility() {
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !ASKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        trusted_with(true, trust_targets());
    }
    open_settings(&accessibility_url());
}

/// The System Settings page for window access. `Privacy_Accessibility` on
/// every version (on 27.3 it opens System & App Protection Override);
/// never `Privacy_AccessibilityApps`, which is for assistive apps only.
pub fn accessibility_url() -> String {
    format!("{PANE}Accessibility")
}

/// What System Settings calls the window access page on macOS
/// `major`.`minor`.
pub fn accessibility_page_for(major: u32, minor: u32) -> &'static str {
    match (major, minor) {
        (27, m) if m >= 3 => "System & App Protection Override",
        (27, _) => "Device Control and Data Access",
        (m, _) if m > 27 => "System & App Protection Override",
        _ => "Accessibility",
    }
}

/// The page's name on this Mac.
pub fn accessibility_page() -> &'static str {
    let (major, minor) = os_version();
    accessibility_page_for(major, minor)
}

/// This Mac's macOS version, as (major, minor): (0, 0) if it won't say.
fn os_version() -> (u32, u32) {
    let mut buf = [0u8; 32];
    let mut len = buf.len();
    let ok = unsafe { libc::sysctlbyname(c"kern.osproductversion".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
    if !ok {
        return (0, 0);
    }
    parse_version(&String::from_utf8_lossy(&buf[..len.min(buf.len())]))
}

/// "27.3" or "27.3.1" as (27, 3).
fn parse_version(text: &str) -> (u32, u32) {
    let mut parts = text.trim_end_matches('\0').trim().split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// Whether Managr may control `bundle` with Apple Events, without asking.
fn automation(bundle: &str) -> Status {
    let mut desc = AEDesc { kind: 0, data: std::ptr::null_mut() };
    unsafe {
        if AECreateDesc(TYPE_APPLICATION_BUNDLE_ID, bundle.as_ptr().cast(), bundle.len() as isize, &mut desc) != 0 {
            return Status::Unknown;
        }
        let result = AEDeterminePermissionToAutomateTarget((&desc as *const AEDesc).cast(), TYPE_WILDCARD, TYPE_WILDCARD, false);
        AEDisposeDesc(&mut desc);
        status_of_automation(result)
    }
}

fn status_of_automation(result: i32) -> Status {
    match result {
        0 => Status::Allowed,
        -1743 => Status::Denied,  // errAEEventNotPermitted
        -1744 => Status::NotAsked, // errAEEventWouldRequireUserConsent
        _ => Status::Unknown,      // procNotFound (-600): not running
    }
}

fn calendars() -> Status {
    // EKAuthorizationStatus: 0 not determined, 1 restricted, 2 denied,
    // 3 full access (macOS 14+), 4 write only.
    let status: isize = unsafe { msg_send![objc2::class!(EKEventStore), authorizationStatusForEntityType: 0usize] };
    match status {
        3 => Status::Allowed,
        0 => Status::NotAsked,
        _ => Status::Denied,
    }
}

fn app_name(bundle: &str) -> Option<String> {
    crate::pin::app_path(bundle).and_then(|p| {
        std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())
    })
}

const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_";

fn permission(key: &str, title: &str, why: &str, if_not: &str, status: Status, pane: &str) -> Permission {
    Permission { key: key.into(), title: title.into(), why: why.into(), if_not: if_not.into(), status, settings_url: format!("{PANE}{pane}") }
}

/// Every permission Managr uses, checked now: its own and its built-in
/// mods'.
pub fn all() -> Vec<Permission> {
    let mut out = vec![
        permission(
            "accessibility",
            "Window access",
            "Lists windows, brings them forward, shows badges.",
            "Without it, the rail can't tell which apps have windows.",
            accessibility(), "Accessibility"),
        permission(
            "screenRecording",
            "Screen Recording",
            "Small pictures of your windows in popovers. Nothing is saved.",
            "Without it, popovers list windows by name only.",
            if crate::capture::allowed() { Status::Allowed } else { Status::NotAsked }, "ScreenCapture"),
        permission("calendar", "Calendars", "Shows your next event.", "Without it, no events show.", calendars(), "Calendars"),
    ];
    // Location, only once asked: Managr asks the first time a mod wants
    // the Wi-Fi network's name, never ahead.
    let location = crate::wifi::location();
    if shows_location(location) {
        out.push(permission(
            "location",
            "Location",
            "Shows your Wi-Fi network's name. Managr doesn't use or store where you are.",
            "Without it, mods can't show the network's name.",
            location, "LocationServices"));
    }
    // Automation, for each installed app a built-in mod declares and Managr
    // has asked about.
    let declared: Vec<String> = crate::mods::names().into_iter().filter(|n| crate::mods::is_trusted(n)).flat_map(|n| crate::mods::capabilities(&n)).collect();
    let used = crate::state::get_strings(AUTOMATION_USED);
    for bundle in automation_targets(&declared) {
        let Some(name) = app_name(&bundle) else { continue };
        // Only once asked (allowed or not): an app you never used with
        // Managr has nothing to show, and Managr never asks ahead.
        // Not running reads Unknown: shown only if Managr has scripted it.
        let status = automation(&bundle);
        if !shows_automation(status, used.contains(&bundle)) {
            continue;
        }
        let why = format!("Reads and controls {name}.");
        let if_not = format!("Without it, those mods can't read or control {name}.");
        out.push(permission(&format!("automation:{bundle}"), &format!("Control {name}"), &why, &if_not, status, "Automation"));
    }
    out
}

/// Whether the Location row shows: once macOS has asked.
fn shows_location(status: Status) -> bool {
    matches!(status, Status::Allowed | Status::Denied)
}

/// state.json's list of apps Managr has sent scripts to.
const AUTOMATION_USED: &str = "automation_used";

/// Whether an Automation row shows: decided, or an app Managr has scripted.
fn shows_automation(status: Status, used: bool) -> bool {
    matches!(status, Status::Allowed | Status::Denied) || used
}

/// Records that scripts went to `bundles` (once each).
pub fn note_automation(bundles: &[String]) {
    let mut used = crate::state::get_strings(AUTOMATION_USED);
    let before = used.len();
    for b in bundles {
        if !b.is_empty() && !used.contains(b) {
            used.push(b.clone());
        }
    }
    if used.len() != before
        && let Err(e) = crate::state::try_set(AUTOMATION_USED, serde_json::json!(used))
    {
        eprintln!("managr: can't record scripted apps: {e}");
    }
}

/// The apps named by `automation:<bundle id>` capabilities, once each, in
/// order (`automation:*` names none).
pub fn automation_targets(capabilities: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in capabilities {
        if let Some(b) = c.strip_prefix("automation:")
            && b != "*"
            && !out.iter().any(|o| o == b)
        {
            out.push(b.to_string());
        }
    }
    out
}

/// Whether a capability uses the permission `key`.
pub fn uses(capability: &str, key: &str) -> bool {
    match capability {
        "automation:*" => key.starts_with("automation:"),
        // Window titles and the Dock's badges are read with window access.
        "windows" | "badges" => key == "accessibility",
        c => c == key,
    }
}

/// The privacy services Preferences › Permissions › Reset… clears for
/// Managr: all of them (`All`), for Managr's own bundle id only, so a
/// service macOS keeps window access under on 27.3 goes too (0041,
/// amended). Location isn't kept by TCC, so it stays as it is (System
/// Settings changes it).
pub const RESET_SERVICES: &[&str] = &["All"];

/// The commands Reset… runs: `tccutil reset <service> <bundle>` for each
/// service (`tccutil reset All dev.irrg.managr`), for one app only. Refuses a bundle id that isn't plainly one
/// (empty, a flag, odd characters): without one, tccutil would reset the
/// service for every app on the Mac.
pub fn reset_commands(bundle: &str) -> Result<Vec<Vec<String>>, String> {
    let plain = bundle.len() > 2
        && !bundle.starts_with(['-', '.'])
        && bundle.contains('.')
        && bundle.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if !plain {
        return Err(format!("{bundle:?} isn't an app's bundle id"));
    }
    Ok(RESET_SERVICES.iter().map(|s| vec!["/usr/bin/tccutil".to_string(), "reset".into(), (*s).into(), bundle.into()]).collect())
}

/// Runs each of reset_commands(bundle) with `run`, all of them even when
/// one fails: Ok, or what failed.
pub fn reset_with(bundle: &str, mut run: impl FnMut(&[String]) -> Result<(), String>) -> Result<(), String> {
    let failed: Vec<String> = reset_commands(bundle)?.iter().filter_map(|c| run(c).err()).collect();
    if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
}

/// Clears what macOS remembers about Managr's own permissions (only
/// `dev.irrg.managr`, never another app's), so it asks again. Only
/// Preferences calls it, on a click after asking.
pub fn reset_managr() -> Result<(), String> {
    reset_with(crate::pin::MANAGR, |argv| {
        let out = std::process::Command::new(&argv[0]).args(&argv[1..]).output().map_err(|e| format!("{}: {e}", argv[2]))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("{}: {}", argv[2], String::from_utf8_lossy(&out.stderr).trim()))
        }
    })
}

/// Opens a System Settings page.
pub fn open_settings(url: &str) {
    let _ = std::process::Command::new("open").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_clears_managrs_own_services_and_no_other_apps() {
        // Every service, for Managr's bundle id alone: one command.
        assert_eq!(reset_commands(crate::pin::MANAGR).unwrap(), vec![vec!["/usr/bin/tccutil", "reset", "All", "dev.irrg.managr"]]);
        let cmds = reset_commands(crate::pin::MANAGR).unwrap();
        assert_eq!(cmds.len(), RESET_SERVICES.len());
        for (c, s) in cmds.iter().zip(RESET_SERVICES) {
            assert_eq!(c, &["/usr/bin/tccutil", "reset", s, "dev.irrg.managr"]);
        }
        // Never without a bundle id (that's every app), nor anything odd.
        for bad in ["", " ", "-a", "All", "dev.irrg.managr extra", "dev;rm", ".x"] {
            assert!(reset_commands(bad).is_err(), "{bad:?}");
        }
        // Run through a fake: every command runs, failures are said.
        let mut ran = Vec::new();
        let done = reset_with("dev.irrg.managr", |c| {
            ran.push(c[2].clone());
            if c[2] == "All" { Err("All: no".into()) } else { Ok(()) }
        });
        assert_eq!(ran, RESET_SERVICES);
        assert_eq!(done, Err("All: no".into()));
        assert_eq!(reset_with("", |_| panic!("ran without a bundle id")), Err("\"\" isn't an app's bundle id".into()));
    }

    #[test]
    fn partial_reads_and_writes_as_its_key() {
        assert_eq!(Status::Partial.key(), "partial");
        assert_eq!(Status::from_key("partial"), Status::Partial);
        assert_eq!(Status::Partial.label(), "Only some apps");
        for s in [Status::Allowed, Status::Denied, Status::NotAsked, Status::Unknown, Status::Partial] {
            assert_eq!(Status::from_key(s.key()), s);
        }
    }

    #[test]
    fn window_access_is_denied_allowed_or_only_some_apps() {
        assert_eq!(accessibility_from(false, None), Status::Denied);
        assert_eq!(accessibility_from(false, Some(true)), Status::Denied);
        // Before 27.3 it's all or nothing.
        assert_eq!(accessibility_from(true, None), Status::Allowed);
        assert_eq!(accessibility_from(true, Some(true)), Status::Allowed);
        assert_eq!(accessibility_from(true, Some(false)), Status::Partial);
    }

    #[test]
    fn without_the_27_3_symbols_there_are_no_targets() {
        // Neither found (26, 27.0–27.2): none, and nothing is read.
        assert!(trust_targets_with(|_| std::ptr::null()).is_none());
        // Only one of the two: none either. (A symbol's address points at
        // the string it holds; usizes stand in for both.)
        static ONE: usize = 1;
        static TWO: usize = 2;
        static NULL: usize = 0;
        let at = |s: &'static usize| (s as *const usize).cast::<std::ffi::c_void>();
        let target = |name: &std::ffi::CStr| name == c"kAXTrustedCheckOptionTargetBundleIdentifier";
        assert!(trust_targets_with(|name| if target(name) { at(&ONE) } else { std::ptr::null() }).is_none());
        // A symbol that holds null counts as missing.
        assert!(trust_targets_with(|_| at(&NULL)).is_none());
        // Both: what each holds.
        assert_eq!(trust_targets_with(|name| if target(name) { at(&ONE) } else { at(&TWO) }), Some((1usize as CFTypeRef, 2usize as CFTypeRef)));
        // A name nothing has: dlsym finds nothing, and Managr carries on.
        assert!(unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"kAXSurelyNoSuchSymbol".as_ptr()) }.is_null());
    }

    #[test]
    fn the_page_is_named_as_each_macos_names_it() {
        assert_eq!(accessibility_page_for(26, 4), "Accessibility");
        assert_eq!(accessibility_page_for(27, 0), "Device Control and Data Access");
        assert_eq!(accessibility_page_for(27, 2), "Device Control and Data Access");
        assert_eq!(accessibility_page_for(27, 3), "System & App Protection Override");
        assert_eq!(accessibility_page_for(28, 0), "System & App Protection Override");
        assert_eq!(parse_version("27.3"), (27, 3));
        assert_eq!(parse_version("27.3.1\0"), (27, 3));
        assert_eq!(parse_version("26"), (26, 0));
        assert!(accessibility_url().ends_with("?Privacy_Accessibility"));
    }

    #[test]
    fn automation_results_read_as_statuses() {
        assert_eq!(status_of_automation(0), Status::Allowed);
        assert_eq!(status_of_automation(-1743), Status::Denied);
        assert_eq!(status_of_automation(-1744), Status::NotAsked);
        assert_eq!(status_of_automation(-600), Status::Unknown);
    }

    #[test]
    fn automation_rows_show_once_decided_or_used() {
        assert!(shows_automation(Status::Allowed, false));
        assert!(shows_automation(Status::Denied, false));
        assert!(!shows_automation(Status::Unknown, false));
        assert!(!shows_automation(Status::NotAsked, false));
        assert!(shows_automation(Status::Unknown, true));
    }

    #[test]
    fn the_location_row_shows_once_asked() {
        assert!(shows_location(Status::Allowed));
        assert!(shows_location(Status::Denied));
        assert!(!shows_location(Status::NotAsked));
        assert!(!shows_location(Status::Unknown));
    }

    #[test]
    fn capabilities_map_to_permissions() {
        assert!(uses("location", "location"));
        assert!(uses("calendar", "calendar"));
        assert!(uses("automation:*", "automation:com.apple.Music"));
        assert!(uses("automation:com.apple.Music", "automation:com.apple.Music"));
        assert!(!uses("automation:com.apple.finder", "automation:com.apple.Music"));
        assert!(!uses("screenRecording", "calendar"));
        let caps: Vec<String> = ["automation:a", "calendar", "automation:*", "automation:b", "automation:a"].map(String::from).to_vec();
        assert_eq!(automation_targets(&caps), vec!["a", "b"]);
    }
}
