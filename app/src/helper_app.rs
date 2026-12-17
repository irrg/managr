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

/// A helper app in Application Support's `dir` (`<folder>.app`), named
/// `title` with bundle id `bundle_id`, running a signed copy of Managr's
/// program: how a tile gets its own name in ⌘-Tab (`Tiles/`), and a mod
/// its own permissions (`brokers/`, `background`: no window or Dock icon).
pub fn helper_app(dir: &str, folder: &str, title: &str, bundle_id: &str, background: bool, managr: &std::path::Path) -> Option<std::path::PathBuf> {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let plugin = folder;
    let app = mods::support().join(dir).join(format!("{folder}.app"));
    let kind = if background { "LSBackgroundOnly" } else { "LSUIElement" };
    // One build at a time per helper, whichever process asks (Managr, a
    // tile, two calls at once): two at once copied over each other.
    let _building = crate::pin::lock_file(&mods::support().join(dir).join(format!("{folder}.lock")), true);
    let macos = app.join("Contents/MacOS");
    std::fs::create_dir_all(&macos).ok()?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>{bundle_id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>managr</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>{kind}</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>{name} reads and controls apps it shows (Music, browsers).</string>
  <key>NSCalendarsFullAccessUsageDescription</key><string>{name} shows today's events from your calendars.</string>
</dict></plist>
"#,
        name = esc(title)
    );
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
    let mark = format!("{}:{:?}", source.len(), source.modified().ok());
    let stale = std::fs::read_to_string(&stamp).ok().as_deref() != Some(mark.as_str()) || !copy.is_file();
    if stale || fresh {
        let cloned = !stale || {
            let _ = std::fs::remove_file(&copy);
            std::process::Command::new("cp").arg("-c").arg(&exe).arg(&copy).status().ok()?.success()
        };
        // With Managr's own certificate when it has one: macOS ties what
        // you've allowed to it, so a rebuild (a new copy, signed again)
        // keeps your permissions. Ad hoc otherwise.
        let identity = signing_identity(managr);
        let signed = cloned && std::process::Command::new("codesign").args(["--force", "--sign", &identity]).arg(&app).status().ok()?.success();
        if !signed {
            eprintln!("managr: cannot make the helper app for {plugin}");
            return None;
        }
        let _ = std::fs::write(&stamp, mark);
    }
    Some(app)
}
