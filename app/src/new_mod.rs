//! Preferences › Mods › New Mod with AI…: makes `~/.config/managr/mods/<name>/`
//! with a minimal mod that passes `managr check` (`app/scaffold/`), and the
//! starter prompt for a coding agent.
//!
//! Only plain names (lowercase letters, digits and single dashes), never a
//! built-in mod's (yours would replace it), and never over anything already
//! there: the folder is made fresh and its files created new, without
//! following links.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The new mod's files, with `{{title}}` for its title.
pub const MOD_JSON: &str = include_str!("../scaffold/mod.json");
pub const MAIN_JS: &str = include_str!("../scaffold/main.js");

/// Ok for a name a new mod's folder may have: 1 to 40 of a-z, 0-9 and
/// single dashes, starting with a letter and not ending with a dash.
pub fn check_name(name: &str) -> Result<(), String> {
    let ok = (1..=40).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.ends_with('-')
        && !name.contains("--");
    if ok { Ok(()) } else { Err("A mod's name is lowercase letters, digits and dashes, starting with a letter (like world-clock).".into()) }
}

/// The title a name gives, in sentence case: `world-clock` is "World clock".
pub fn title(name: &str) -> String {
    let words = name.replace('-', " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

/// A scaffold file with its title filled in.
pub fn fill(template: &str, name: &str) -> String {
    template.replace("{{title}}", &title(name))
}

/// Makes the mod `name` in `mods` (the mods folder, made if needed, never
/// a link) and returns its folder. `built_in`: whether a name is a
/// built-in mod's.
pub fn create(mods: &Path, name: &str, built_in: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
    check_name(name)?;
    if built_in(name) {
        return Err(format!("{name} is a built-in mod's name, and yours would replace it: pick another (or use Edit a Copy to change {name})."));
    }
    crate::paths::real_dir(mods)?;
    let dir = mods.join(name);
    // Fails if anything (a folder, a file, a link) is there already.
    std::fs::create_dir(&dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("There's already something called {name} in the mods folder: pick another name."),
        _ => format!("cannot make {}: {e}", dir.display()),
    })?;
    let written = (|| -> std::io::Result<()> {
        for (file, template) in [("mod.json", MOD_JSON), ("main.js", MAIN_JS)] {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(dir.join(file))?;
            f.write_all(fill(template, name).as_bytes())?;
        }
        Ok(())
    })();
    if let Err(e) = written {
        // Only what was made here.
        for file in ["mod.json", "main.js"] {
            let _ = std::fs::remove_file(dir.join(file));
        }
        let _ = std::fs::remove_dir(&dir);
        return Err(format!("cannot write {}: {e}", dir.display()));
    }
    Ok(dir)
}

/// The prompt to paste into a coding agent for the new mod at `dir`;
/// `root` is your folder (~/.config/managr), where the guide is beside
/// settings.json and the mods; `program` is Managr's program, for when
/// `managr` isn't on PATH.
pub fn prompt(dir: &Path, root: &Path, program: &Path) -> String {
    format!(
        "I'd like a new Managr mod. Its folder is ready, with a starting point that passes the check:

  {dir}

Use the managr skill (or run `managr --skill` and follow it), and read AGENTS.md in {root} before you start (and AGENTS.local.md there, if present). Everything of mine for Managr is in that folder: settings.json, the mods, the guide.

Run `managr check \"{dir}\"` after every edit, and fix what it says until it passes. Then look at it in the running app with `managr shot /tmp/managr-shot.png`. If `managr` isn't found, use {program}.

The mod only gets the capabilities it declares in mod.json, each with a \"why\" that Managr shows me in Preferences › Permissions. Declare only what it needs, and say plainly why.

If what follows is empty or unclear, ask me before you build anything.

What the mod should do:
",
        dir = dir.display(),
        root = root.display(),
        program = program.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("managr-new-mod-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn names_are_plain() {
        for good in ["clock", "world-clock", "wifi2", "a"] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in ["", "Clock", "2clock", "-clock", "clock-", "world--clock", "a b", "a/b", "..", ".hidden", "café", "a_b", &"x".repeat(41)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(title("world-clock"), "World clock");
        assert_eq!(title("wifi"), "Wifi");
    }

    #[test]
    fn a_new_mod_is_made_and_passes_the_static_check() {
        let mods = temp("make").join("mods");
        let dir = create(&mods, "world-clock", &none).unwrap();
        assert_eq!(dir, mods.join("world-clock"));
        let manifest = crate::mods::check_files(&dir, true).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(manifest["title"], "World clock");
        assert!(crate::assets::has_icon(manifest["icon"].as_str().unwrap()));
        assert!(crate::mods::hard_coded_colours(&dir.join("main.js")).is_empty());
        let js = std::fs::read_to_string(dir.join("main.js")).unwrap();
        assert!(js.contains("theme()") && js.contains("\"World clock\"") && !js.contains("{{"));
        // (app/tests/check.rs runs the full check, rendering it, on the same files.)
    }

    #[test]
    fn nothing_is_overwritten_and_odd_names_or_built_ins_are_refused() {
        let mods = temp("refuse");
        std::fs::create_dir_all(mods.join("clock")).unwrap();
        std::fs::write(mods.join("clock/main.js"), "mine").unwrap();
        assert!(create(&mods, "clock", &none).is_err());
        assert_eq!(std::fs::read_to_string(mods.join("clock/main.js")).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(mods.join("clock")).unwrap().count(), 1);
        // A file, or a link, where the folder would go.
        std::fs::write(mods.join("note"), "x").unwrap();
        assert!(create(&mods, "note", &none).is_err());
        let outside = temp("refuse-outside");
        std::os::unix::fs::symlink(&outside, mods.join("linked")).unwrap();
        assert!(create(&mods, "linked", &none).is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        for bad in ["../escape", "a/b", "Clock", ""] {
            assert!(create(&mods, bad, &none).is_err(), "{bad:?}");
        }
        assert!(!mods.parent().unwrap().join("escape").exists());
        assert!(create(&mods, "rail", &|n| n == "rail").is_err());
        assert!(!mods.join("rail").exists());
    }

    #[test]
    fn the_prompt_names_the_folder_the_skill_and_the_check() {
        let p = prompt(Path::new("/Users/me/.config/managr/mods/clock"), Path::new("/Users/me/.config/managr"), Path::new("/Applications/Managr.app/Contents/MacOS/managr"));
        assert!(p.contains("/Users/me/.config/managr/mods/clock"));
        assert!(p.contains("managr skill") && p.contains("managr --skill"));
        assert!(p.contains("managr check \"/Users/me/.config/managr/mods/clock\"") && p.contains("after every edit"));
        assert!(p.contains("AGENTS.md in /Users/me/.config/managr before"));
        assert!(!p.contains("Application Support"));
        assert!(p.contains("capabilities it declares") && p.contains("Preferences › Permissions"));
        assert!(p.contains("/Applications/Managr.app/Contents/MacOS/managr"));
        // Typed last in a terminal: the description goes at the very end.
        assert!(p.ends_with("What the mod should do:\n"));
    }

    #[test]
    fn a_linked_mods_folder_is_never_written_through() {
        let d = temp("linked-mods");
        std::fs::create_dir_all(d.join("real")).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("mods")).unwrap();
        assert!(create(&d.join("mods"), "clock", &none).unwrap_err().contains("link"));
        assert_eq!(std::fs::read_dir(d.join("real")).unwrap().count(), 0);
    }
}
