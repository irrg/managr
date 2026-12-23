//! `managr://open/<mod>` and `managr open <mod>`: open a launchable mod's
//! tile, or bring it forward (decision 0035).
//!
//! Any web page or app can send a managr:// link, so the link does one
//! thing only: the whole URL must be `managr://open/<name>`, the name
//! plain (letters, digits and dashes), naming a mod that's switched on and
//! has `"launch": true`. No other verb, no query, nothing passed to the
//! mod. Anything else is refused with a line in the log and nothing else.

use std::time::{Duration, Instant};

/// The URL's scheme, registered in Managr's Info.plist (bundle.sh).
pub const SCHEME: &str = "managr";

/// A mod's name as a link may give it: 1 to 64 ASCII letters, digits and
/// dashes, starting with a letter or digit.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The mod a managr:// URL opens: exactly `managr://open/<name>` (the
/// scheme in any case, as URLs allow), or why not.
pub fn mod_in(url: &str) -> Result<&str, &'static str> {
    if url.len() > 100 {
        return Err("too long");
    }
    let (scheme, rest) = url.split_once("://").ok_or("not a managr:// link")?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return Err("not a managr:// link");
    }
    let name = rest.strip_prefix("open/").ok_or("the only verb is open")?;
    if !valid_name(name) {
        return Err("not a plain mod name");
    }
    Ok(name)
}

/// The mod a link opens, when `launchable` (on, with `"launch": true`)
/// says it's one that may; else why not.
pub fn verdict(url: &str, launchable: &dyn Fn(&str) -> bool) -> Result<String, String> {
    let name = mod_in(url).map_err(String::from)?;
    if !launchable(name) {
        return Err(format!("no mod {name:?} that opens as a tile is on"));
    }
    Ok(name.to_string())
}

/// Opens the tiles Managr was sent links for (openURLs, on the main
/// thread): each a launchable mod that's on, at most once every two
/// seconds each, so a page sending a link over and over opens one tile.
pub fn handle(urls: Vec<String>) {
    static LAST: std::sync::Mutex<Vec<(String, Instant)>> = std::sync::Mutex::new(Vec::new());
    for url in urls.into_iter().take(8) {
        // As sent, quoted and cut short: it's from anyone.
        let shown: String = url.chars().take(120).collect();
        let launchable = crate::mods::launchable();
        let name = match verdict(&url, &|n| launchable.iter().any(|(l, _)| l == n)) {
            Ok(n) => n,
            Err(why) => {
                eprintln!("managr: refused the link {shown:?}: {why}");
                continue;
            }
        };
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        last.retain(|(_, at)| at.elapsed() < Duration::from_secs(2));
        if last.iter().any(|(n, _)| *n == name) {
            eprintln!("managr: ignored the link {shown:?}: {name} was just opened");
            continue;
        }
        last.push((name.clone(), Instant::now()));
        eprintln!("managr: opening {name} for a managr:// link");
        crate::mods::open_tile_later(name);
    }
}

/// `managr open <mod>`: sends the link to this Managr.app, which starts
/// if it isn't running (in the background; the tile comes forward).
pub fn command(args: &[String]) -> i32 {
    let [name] = args else {
        eprintln!("usage: managr open <mod>");
        return 2;
    };
    if !valid_name(name) {
        eprintln!("managr: {name:?} isn't a mod's name");
        return 1;
    }
    if !crate::mods::launchable().iter().any(|(n, _)| n == name) {
        eprintln!("managr: no mod {name:?} that opens as a tile is on (it needs \"launch\": true in its mod.json, and to be on in Preferences)");
        return 1;
    }
    let Some(app) = crate::pin::app_bundle() else {
        eprintln!("managr: cannot find Managr.app");
        return 1;
    };
    let url = format!("{SCHEME}://open/{name}");
    match std::process::Command::new("open").arg("-g").arg("-a").arg(&app).arg(&url).status() {
        Ok(s) if s.success() => 0,
        _ => {
            eprintln!("managr: cannot open {url}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_one_plain_mod_and_nothing_else() {
        assert_eq!(mod_in("managr://open/wifi"), Ok("wifi"));
        assert_eq!(mod_in("MANAGR://open/my-mod2"), Ok("my-mod2"));
        for bad in [
            "managr://open/../x",
            "managr://open/..",
            "managr://open/",
            "managr://open/wifi/",
            "managr://open/wifi?x=1",
            "managr://open/wifi#a",
            "managr://open/wi%66i",
            "managr://open/-wifi",
            "managr://open/wi fi",
            "managr://open/wifi\n",
            "managr://open/wïfi",
            "managr://Open/wifi",
            "managr://close/wifi",
            "managr://open//wifi",
            "managr:open/wifi",
            "managr:///open/wifi",
            "http://open/wifi",
            "managrx://open/wifi",
        ] {
            assert!(mod_in(bad).is_err(), "{bad:?}");
        }
        assert!(mod_in(&format!("managr://open/{}", "a".repeat(65))).is_err());
        assert!(mod_in(&format!("managr://open/{}", "a".repeat(64))).is_ok());
    }

    #[test]
    fn links_to_mods_that_dont_launch_are_refused() {
        let launchable = |n: &str| n == "wifi";
        assert_eq!(verdict("managr://open/wifi", &launchable), Ok("wifi".into()));
        assert!(verdict("managr://open/nonexistent", &launchable).is_err());
        assert!(verdict("managr://open/calendar", &launchable).is_err());
        assert!(verdict("managr://open/../x", &|_| true).is_err());
    }

    #[test]
    fn names_are_plain() {
        assert!(valid_name("wifi") && valid_name("world-clock") && valid_name("A1"));
        assert!(!valid_name("") && !valid_name(".x") && !valid_name("a/b") && !valid_name("a_b") && !valid_name("-a"));
    }
}
