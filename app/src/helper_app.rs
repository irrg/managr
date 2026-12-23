//! Helper apps: small bundles in Application Support that run a signed
//! copy of Managr's program under a name and bundle id of their own. Tiles
//! use them for their name in ⌘-Tab, and mods' brokers for permissions of
//! their own. Also how Managr launches one.

use crate::mods;

/// Where tiles, Preferences and brokers, opened by Managr, say what went
/// wrong.
pub const SUB_LOG: &str = "/tmp/managr-sub.log";

/// `open` with `flags`, logging to SUB_LOG, for `app` with `args` passed
/// to its program. The caller spawns it or waits for it.
pub fn open(flags: &[&str], app: &std::path::Path, args: &[&str]) -> std::process::Command {
    let mut command = std::process::Command::new("open");
    command.args(flags).args(["--stdout", SUB_LOG, "--stderr", SUB_LOG]).arg(app).arg("--args").args(args);
    command
}

/// The certificate Managr.app is signed with ("Authority" in codesign's
/// description), or "-" (ad hoc) when it has none.
fn signing_identity(managr: &std::path::Path) -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| {
        std::process::Command::new("codesign")
            .args(["-dvv"])
            .arg(managr)
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .find_map(|l| l.strip_prefix("Authority=").map(String::from))
            })
            .unwrap_or_else(|| "-".into())
    })
    .clone()
}

/// What the hardened runtime lets helpers do, as for Managr (bundle.sh).
const ENTITLEMENTS: &str = include_str!("../Managr.entitlements");

/// The key in a helper's Info.plist naming the Managr.app it was made
/// from: a tile finds the built-in mods there (mods::builtin_dir). Only an
/// app whose bundle id is Managr's is taken (mods::helpers_managr): the
/// running helper's signature check doesn't cover its Info.plist.
pub const MANAGR_APP_KEY: &str = "ManagrApp";

/// The key in a tile's Info.plist naming the mod it shows: opened with no
/// arguments (Spotlight, Finder, the rail), the tile shows that mod
/// (tile::launched). With the bundle id, also Managr's mark on the apps it
/// makes in ~/Applications/Managr (launchable.rs).
pub const MOD_KEY: &str = "ManagrMod";

/// What a helper app is: its name, bundle id, how it runs, and for a tile
/// its mod and that mod's icon (a Lucide name, drawn into AppIcon.icns).
pub struct Spec<'a> {
    pub title: &'a str,
    pub bundle_id: &'a str,
    /// No window or Dock icon (mods' helpers); else an agent app that a
    /// tile makes regular as it opens.
    pub background: bool,
    pub mod_name: Option<&'a str>,
    pub icon: Option<&'a str>,
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The helper's Info.plist: named `title` (escaped), with `bundle_id`, in
/// the background (no window or Dock icon) or as an agent app.
pub(crate) fn info_plist(spec: &Spec, managr: &std::path::Path) -> String {
    let kind = if spec.background { "LSBackgroundOnly" } else { "LSUIElement" };
    let mut extra = String::new();
    if let Some(m) = spec.mod_name {
        extra.push_str(&format!("\n  <key>{MOD_KEY}</key><string>{}</string>", esc(m)));
    }
    if let Some(i) = spec.icon {
        // The icon's name too: a new icon changes the Info.plist, so the
        // app is drawn and signed again.
        extra.push_str(&format!("\n  <key>CFBundleIconFile</key><string>AppIcon</string>\n  <key>ManagrIcon</key><string>{}</string>", esc(i)));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>{bundle_id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>managr</string>
  <key>{MANAGR_APP_KEY}</key><string>{managr}</string>{extra}
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>{kind}</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>{name} reads and controls apps it shows (Music, browsers).</string>
  <key>NSCalendarsFullAccessUsageDescription</key><string>{name} shows today's events from your calendars.</string>
  <key>NSLocationUsageDescription</key><string>{name} shows your Wi-Fi network's name. macOS only gives an app the network's name with Location access. It doesn't use or store your location.</string>
  <key>NSLocationWhenInUseUsageDescription</key><string>{name} shows your Wi-Fi network's name. macOS only gives an app the network's name with Location access. It doesn't use or store your location.</string>
</dict></plist>
"#,
        bundle_id = esc(spec.bundle_id),
        name = esc(spec.title),
        managr = esc(&managr.to_string_lossy())
    )
}

/// A string value in an Info.plist Managr wrote (`<key>k</key><string>v</string>`,
/// as info_plist writes it), unescaped. None for any other shape.
pub fn plist_string(plist: &str, key: &str) -> Option<String> {
    let (_, rest) = plist.split_once(&format!("<key>{key}</key><string>"))?;
    let (value, _) = rest.split_once("</string>")?;
    Some(value.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// Whether the helper's copy of Managr's program must be made again: its
/// stamp (None: none) isn't `mark` (Managr's program now), or the copy's gone.
fn is_stale(stamp: Option<&str>, mark: &str, copy_exists: bool) -> bool {
    stamp != Some(mark) || !copy_exists
}

/// A helper app in Application Support's `dir` (`<folder>.app`), named
/// `title` with bundle id `bundle_id`, running a signed copy of Managr's
/// program: how a mod gets its own permissions (`brokers/`, `background`:
/// no window or Dock icon), and a tile its own name in ⌘-Tab (`Tiles/`,
/// through tile.rs, which gives it its mod and icon).
pub fn helper_app(dir: &str, folder: &str, title: &str, bundle_id: &str, background: bool, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    let spec = Spec { title, bundle_id, background, mod_name: None, icon: None };
    helper_app_in(dir, folder, &spec, managr)
}

/// helper_app with a whole Spec.
pub fn helper_app_in(dir: &str, folder: &str, spec: &Spec, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    let plumbing = mods::support().join(dir);
    let app = plumbing.join(format!("{folder}.app"));
    build(&app, &plumbing, folder, spec, managr, &crate::icons::mod_icns).map(|_| app)
}

/// Makes or brings up to date the helper app `app` (its folder made if
/// missing) as `spec` says, running a signed copy of `managr`'s program.
/// Managr's notes on it (`<key>.stamp`, `.lock`, and `.entitlements` while
/// it signs) go in `plumbing`, never beside the app unless that's where
/// `plumbing` is. `icns` draws a Lucide icon as an .icns, asked only when
/// the app is made or changes. Some(true) when it was (re)made.
pub fn build(
    app: &std::path::Path,
    plumbing: &std::path::Path,
    key: &str,
    spec: &Spec,
    managr: &std::path::Path,
    icns: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<bool> {
    let name = spec.title;
    // One build at a time per helper, whichever process asks (Managr, a
    // tile, two calls at once): two at once copied over each other.
    let _building = crate::pin::lock_file(&plumbing.join(format!("{key}.lock")), true);
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).ok()?;
    let plist = info_plist(spec, managr);
    // Written (and so signed again) only when it changes.
    let info = app.join("Contents/Info.plist");
    let fresh = std::fs::read_to_string(&info).ok().as_deref() != Some(plist.as_str());
    // Its own copy of Managr's program, signed for this bundle: a link
    // (symbolic or hard) leaves the process Managr's, or its signature
    // Managr's. A clone (APFS shares the space), made again when Managr's
    // program changes (a new build), then signed ad hoc as a whole bundle.
    let exe = managr.join("Contents/MacOS/managr");
    let copy = macos.join("managr");
    // Beside the bundle, not in it: a signature covers what's inside.
    let _ = std::fs::remove_file(app.join("Contents/managr.stamp"));
    let stamp = plumbing.join(format!("{key}.stamp"));
    let source = std::fs::metadata(&exe).ok()?;
    // "rt": signed with the hardened runtime (older helpers weren't).
    let mark = format!("rt:{}:{:?}", source.len(), source.modified().ok());
    let icon_file = app.join("Contents/Resources/AppIcon.icns");
    let icon_missing = spec.icon.is_some() && !icon_file.is_file();
    let stale = is_stale(std::fs::read_to_string(&stamp).ok().as_deref(), &mark, copy.is_file());
    if !(stale || fresh || icon_missing) {
        return Some(false);
    }
    // No stamp while it changes: a change cut short (signing failed, a
    // crash) is made again next time, never taken as current.
    let _ = std::fs::remove_file(&stamp);
    if fresh {
        std::fs::write(&info, &plist).ok()?;
    }
    // The icon, inside the bundle (so before signing); drawn again with a
    // new Managr too, which may draw it differently.
    match spec.icon {
        Some(icon) if fresh || stale || icon_missing => match icns(icon) {
            Some(bytes) => {
                let _ = std::fs::create_dir_all(app.join("Contents/Resources"));
                let _ = std::fs::write(&icon_file, bytes);
            }
            None => eprintln!("managr: cannot draw the icon {icon:?} for {name}"),
        },
        Some(_) => {}
        None => {
            let _ = std::fs::remove_file(&icon_file);
        }
    }
    let cloned = !stale || {
        let _ = std::fs::remove_file(&copy);
        std::process::Command::new("cp").arg("-c").arg(&exe).arg(&copy).status().ok()?.success()
    };
    // With Managr's own certificate when it has one: macOS ties what
    // you've allowed to it, so a rebuild (a new copy, signed again)
    // keeps your permissions. Ad hoc otherwise.
    // The hardened runtime (library validation included), with
    // Managr's entitlements: Managr's socket and mods' helpers answer
    // only callers signed with it.
    let identity = signing_identity(managr);
    let entitlements = plumbing.join(format!("{key}.entitlements"));
    let _ = std::fs::create_dir_all(plumbing);
    let _ = std::fs::write(&entitlements, ENTITLEMENTS);
    let signed = cloned
        && std::process::Command::new("codesign")
            .args(["--force", "--options", "runtime", "--entitlements"])
            .arg(&entitlements)
            .args(["--sign", &identity])
            .arg(app)
            .status()
            .ok()?
            .success();
    let _ = std::fs::remove_file(&entitlements);
    if !signed {
        eprintln!("managr: cannot make the helper app for {name}");
        return None;
    }
    let _ = std::fs::write(&stamp, mark);
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plists_escape_the_title_and_say_how_it_runs() {
        let spec = Spec { title: "Managr A&B <x>", bundle_id: "dev.irrg.managr.mod.ab", background: true, mod_name: None, icon: None };
        let p = info_plist(&spec, std::path::Path::new("/Applications/Managr.app"));
        assert!(p.contains("<key>ManagrApp</key><string>/Applications/Managr.app</string>"), "{p}");
        assert!(p.contains("<string>Managr A&amp;B &lt;x&gt;</string>"), "{p}");
        assert!(!p.contains("A&B") && !p.contains("<x>"), "{p}");
        assert_eq!(plist_string(&p, "CFBundleName").as_deref(), Some("Managr A&B <x>"));
        assert!(!p.contains(MOD_KEY) && !p.contains("CFBundleIconFile"));
        assert!(p.contains("<key>CFBundleIdentifier</key><string>dev.irrg.managr.mod.ab</string>"));
        assert!(p.contains("<key>LSBackgroundOnly</key>") && !p.contains("LSUIElement"));
        let spec = Spec { title: "Tile", bundle_id: "dev.irrg.managr.tile.x", background: false, mod_name: Some("x"), icon: Some("wifi") };
        let p = info_plist(&spec, std::path::Path::new("/Applications/Managr.app"));
        assert_eq!(plist_string(&p, MOD_KEY).as_deref(), Some("x"));
        assert_eq!(plist_string(&p, "CFBundleIconFile").as_deref(), Some("AppIcon"));
        assert_eq!(plist_string(&p, "ManagrIcon").as_deref(), Some("wifi"));
        assert!(p.contains("<key>LSUIElement</key>") && !p.contains("LSBackgroundOnly"));
        assert!(p.contains("<key>NSLocationUsageDescription</key>") && p.contains("<key>NSLocationWhenInUseUsageDescription</key>"));
    }

    #[test]
    fn entitlements_are_only_apple_events_calendars_and_location() {
        assert!(ENTITLEMENTS.contains("com.apple.security.automation.apple-events"));
        assert!(ENTITLEMENTS.contains("com.apple.security.personal-information.calendars"));
        assert!(ENTITLEMENTS.contains("com.apple.security.personal-information.location"));
        assert_eq!(ENTITLEMENTS.matches("<key>").count(), 3);
    }

    #[test]
    fn stale_when_the_stamp_differs_or_the_copy_is_gone() {
        assert!(!is_stale(Some("10:t"), "10:t", true));
        assert!(is_stale(Some("9:t"), "10:t", true));
        assert!(is_stale(None, "10:t", true));
        assert!(is_stale(Some("10:t"), "10:t", false));
    }
}
