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

/// The helper's Info.plist: named `title` (escaped), with `bundle_id`, in
/// the background (no window or Dock icon) or as an agent app.
/// The key in a helper's Info.plist naming the Managr.app it was made
/// from: a tile finds the built-in mods there (mods::builtin_dir). Only an
/// app whose bundle id is Managr's is taken (mods::helpers_managr): the
/// running helper's signature check doesn't cover its Info.plist.
pub const MANAGR_APP_KEY: &str = "ManagrApp";

fn info_plist(title: &str, bundle_id: &str, background: bool, managr: &std::path::Path) -> String {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let kind = if background { "LSBackgroundOnly" } else { "LSUIElement" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>{bundle_id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>managr</string>
  <key>{MANAGR_APP_KEY}</key><string>{managr}</string>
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
        name = esc(title),
        managr = esc(&managr.to_string_lossy())
    )
}

/// Whether the helper's copy of Managr's program must be made again: its
/// stamp (None: none) isn't `mark` (Managr's program now), or the copy's gone.
fn is_stale(stamp: Option<&str>, mark: &str, copy_exists: bool) -> bool {
    stamp != Some(mark) || !copy_exists
}

/// A helper app in Application Support's `dir` (`<folder>.app`), named
/// `title` with bundle id `bundle_id`, running a signed copy of Managr's
/// program: how a tile gets its own name in ⌘-Tab (`Tiles/`), and a mod
/// its own permissions (`brokers/`, `background`: no window or Dock icon).
pub fn helper_app(dir: &str, folder: &str, title: &str, bundle_id: &str, background: bool, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    let plugin = folder;
    let app = mods::support().join(dir).join(format!("{folder}.app"));
    // One build at a time per helper, whichever process asks (Managr, a
    // tile, two calls at once): two at once copied over each other.
    let _building = crate::pin::lock_file(&mods::support().join(dir).join(format!("{folder}.lock")), true);
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).ok()?;
    let plist = info_plist(title, bundle_id, background, managr);
    // Written (and so signed again) only when it changes.
    let info = app.join("Contents/Info.plist");
    let fresh = std::fs::read_to_string(&info).ok().as_deref() != Some(plist.as_str());
    if fresh {
        std::fs::write(&info, &plist).ok()?;
    }
    // Its own copy of Managr's program, signed for this bundle: a link
    // (symbolic or hard) leaves the process Managr's, or its signature
    // Managr's. A clone (APFS shares the space), made again when Managr's
    // program changes (a new build), then signed ad hoc as a whole bundle.
    let exe = managr.join("Contents/MacOS/managr");
    let copy = macos.join("managr");
    // Beside the bundle, not in it: a signature covers what's inside.
    let _ = std::fs::remove_file(app.join("Contents/managr.stamp"));
    let stamp = app.with_extension("stamp");
    let source = std::fs::metadata(&exe).ok()?;
    // "rt": signed with the hardened runtime (older helpers weren't).
    let mark = format!("rt:{}:{:?}", source.len(), source.modified().ok());
    let stale = is_stale(std::fs::read_to_string(&stamp).ok().as_deref(), &mark, copy.is_file());
    if stale || fresh {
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
        let entitlements = mods::support().join(dir).join(format!("{folder}.entitlements"));
        let _ = std::fs::write(&entitlements, ENTITLEMENTS);
        let signed = cloned
            && std::process::Command::new("codesign")
                .args(["--force", "--options", "runtime", "--entitlements"])
                .arg(&entitlements)
                .args(["--sign", &identity])
                .arg(&app)
                .status()
                .ok()?
                .success();
        let _ = std::fs::remove_file(&entitlements);
        if !signed {
            eprintln!("managr: cannot make the helper app for {plugin}");
            return None;
        }
        let _ = std::fs::write(&stamp, mark);
    }
    Some(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plists_escape_the_title_and_say_how_it_runs() {
        let p = info_plist("Managr A&B <x>", "dev.irrg.managr.mod.ab", true, std::path::Path::new("/Applications/Managr.app"));
        assert!(p.contains("<key>ManagrApp</key><string>/Applications/Managr.app</string>"), "{p}");
        assert!(p.contains("<string>Managr A&amp;B &lt;x&gt;</string>"), "{p}");
        assert!(!p.contains("A&B") && !p.contains("<x>"), "{p}");
        assert!(p.contains("<key>CFBundleIdentifier</key><string>dev.irrg.managr.mod.ab</string>"));
        assert!(p.contains("<key>LSBackgroundOnly</key>") && !p.contains("LSUIElement"));
        let p = info_plist("Tile", "dev.irrg.managr.tile.x", false, std::path::Path::new("/Applications/Managr.app"));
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
