//! Spaces, Arc-style: each Rift workspace has a name and an icon, kept in
//! settings.json as the `windows` mod's `spaces` (spaces.toml before mod spec
//! 0.2, moved over once). Managr writes the names, the count and the
//! shortcuts (⌥1 is the first space, ⌥⇧1 moves a window there) into its Rift
//! config, so settings.json is the only file to edit.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub name: String,
    pub icon: String,
    /// Apps (bundle ids) whose new windows always open here, however they're
    /// launched: Managr writes these as Rift app rules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct File {
    space: Vec<Space>,
}

fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/managr")
}

pub fn rift_config() -> PathBuf {
    dir().join("rift.toml")
}

const DEFAULT: &str = r#"# managr spaces, in order: ⌥1 is the first, ⌥⇧1 moves the focused window there.
# icon is a Lucide icon name (https://lucide.dev/icons), or any text. Managr copies names and shortcuts into rift.toml on launch.

[[space]]
name = "Home"
icon = "house"

[[space]]
name = "Code"
icon = "code"

[[space]]
name = "Freelance"
icon = "briefcase"

[[space]]
name = "Reading"
icon = "book-open"
"#;

/// The spaces, from settings.json; the first time, moved over from
/// spaces.toml (renamed spaces.toml.moved) or the defaults.
pub fn load() -> Vec<Space> {
    let defaults = || toml::from_str::<File>(DEFAULT).unwrap().space;
    if let Some(list) = crate::settings::get("windows", "spaces") {
        // Yours, even when it can't be used: then the defaults for now, and
        // your text left alone to fix (never overwritten).
        return match serde_json::from_value::<Vec<Space>>(list) {
            Ok(spaces) if !spaces.is_empty() => spaces.into_iter().take(9).collect(),
            Ok(_) => defaults(),
            Err(e) => {
                eprintln!("managr: windows.spaces in settings.json can't be used ({e}); using the default spaces");
                defaults()
            }
        };
    }
    let old = dir().join("spaces.toml");
    let spaces = match std::fs::read_to_string(&old) {
        Ok(text) => parse(&text, &old),
        Err(_) => defaults(),
    };
    // The old file goes only once its spaces are safely saved.
    if store(&spaces).is_ok() && old.exists() {
        let _ = std::fs::rename(&old, dir().join("spaces.toml.moved"));
    }
    spaces
}

fn store(spaces: &[Space]) -> Result<(), String> {
    crate::settings::try_set("windows", "spaces", serde_json::to_value(spaces).unwrap_or_default())
}

/// Spaces from spaces.toml's text: at most nine, or the defaults when it's
/// empty or broken.
fn parse(text: &str, path: &std::path::Path) -> Vec<Space> {
    match toml::from_str::<File>(text) {
        Ok(f) if !f.space.is_empty() => f.space.into_iter().take(9).collect(),
        Ok(_) => toml::from_str::<File>(DEFAULT).unwrap().space,
        Err(e) => {
            eprintln!("managr: {}: {e}", path.display());
            toml::from_str::<File>(DEFAULT).unwrap().space
        }
    }
}

/// Saves the spaces (from Preferences) and re-syncs Rift's config at once.
pub fn save(spaces: &[Space]) -> Result<(), String> {
    store(spaces)?;
    sync_rift_config(spaces)
}

/// The mark on the app rules Managr writes for spaces' apps, so a sync can
/// replace them without touching rules written by hand.
const SPACE_RULE: &str = "# managr: space app";

/// Writes the spaces' count, names and shortcuts into Rift's config, and
/// keeps the pointer settings Managr depends on.
pub fn sync_rift_config(spaces: &[Space]) -> Result<(), String> {
    let path = rift_config();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = rewrite_rift_config(&text, spaces);
    if new != text {
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// A TOML string (quoted and escaped the TOML way: Rust's `{:?}` writes
/// some characters, like an emoji's variation selector, as `\u{fe0f}`,
/// which TOML can't read).
fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// Managr's shortcuts: ⌥1… switch to a space, ⌥⇧1… move a window there.
fn space_keys(count: usize) -> Vec<String> {
    let mut out: Vec<String> = (0..count).map(|i| format!("\"Alt + {}\" = {{ switch_to_workspace = {i} }}", i + 1)).collect();
    out.extend((0..count).map(|i| format!("\"comb1 + {}\" = {{ move_window_to_workspace = {i} }}", i + 1)));
    out
}

/// Rift's config text with Managr's spaces and settings written in.
fn rewrite_rift_config(text: &str, spaces: &[Space]) -> String {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    let names: Vec<String> = spaces.iter().map(|s| format!("\t{}", toml_str(&s.name))).collect();
    // Where the shortcuts go: after the activation key, or (when there's
    // none) at the top of `[keys]`, so they're never just dropped.
    let mut keys_written = false;
    let mut keys_header: Option<usize> = None;
    let mut in_stack_line = false;
    let workspace_key = regex::Regex::new(r#"^"(Alt|comb1) \+ \d" = .*workspace"#).unwrap();
    while let Some(line) = lines.next() {
        if line == "[settings.ui.stack_line]" {
            // Managr doesn't draw Rift's stack bar, and Rift reserves its
            // thickness beside windows while it is enabled.
            out.push(line.to_string());
            in_stack_line = true;
            continue;
        }
        if line.starts_with('[') {
            in_stack_line = false;
        }
        if in_stack_line && line.starts_with("enabled = ") {
            out.push("enabled = false".into());
        } else if line.starts_with("focus_follows_mouse = ") {
            // A Mac focuses on click, and the rail must keep the pointer.
            out.push("focus_follows_mouse = false".into());
        } else if line.starts_with("mouse_follows_focus = ") {
            out.push("mouse_follows_focus = false".into());
        } else if line.starts_with("default_workspace_count = ") {
            out.push(format!("default_workspace_count = {}", spaces.len()));
        } else if line.starts_with("workspace_names = [") {
            // Replace the whole array.
            if !line.trim_end().ends_with(']') {
                for l in lines.by_ref() {
                    if l.trim_start().starts_with(']') {
                        break;
                    }
                }
            }
            out.push("workspace_names = [".into());
            out.push(names.join(",\n"));
            out.push("]".into());
        } else if line.trim_end().ends_with(SPACE_RULE) {
            // Regenerated below, after `app_rules = [`.
        } else if line.trim_start().starts_with("app_rules = [") {
            let rules = spaces.iter().enumerate().flat_map(|(i, space)| {
                space.apps.iter().map(move |app| format!("  {{ app_id = {}, workspace = {i} }}, {SPACE_RULE}", toml_str(app)))
            });
            // On one line (`app_rules = [ ... ]`): opened onto lines, so the
            // rules land inside the brackets.
            let rest = line.trim_start()["app_rules = [".len()..].trim_end();
            if let Some(inner) = rest.strip_suffix(']') {
                out.push("app_rules = [".into());
                out.extend(rules);
                if !inner.trim().is_empty() {
                    out.push(format!("  {}", inner.trim()));
                }
                out.push("]".into());
            } else {
                out.push(line.to_string());
                out.extend(rules);
            }
        } else if workspace_key.is_match(line) {
            // Regenerated below, after the activation key.
        } else if line.starts_with("\"Alt + Z\" = ") {
            out.push(line.to_string());
            out.extend(space_keys(spaces.len()));
            keys_written = true;
        } else {
            if line == "[keys]" {
                keys_header = Some(out.len());
            }
            out.push(line.to_string());
        }
    }
    if !keys_written && let Some(at) = keys_header {
        out.splice(at + 1..at + 1, space_keys(spaces.len()));
    }
    out.join("\n") + "\n"
}

/// Sets how far Rift keeps windows from the edge the rail is on (the
/// rail's width), and the other edge to 0. Rift reloads its config when the
/// file changes, so this applies live.
pub fn set_rail_gap(left: u32, right: u32, bottom: u32) {
    let path = rift_config();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let new = with_outer_gaps(&text, left, right, bottom);
    if new != text {
        let _ = std::fs::write(&path, new);
    }
}

/// Rift's config text with the outer left, right and bottom gaps set.
fn with_outer_gaps(text: &str, left: u32, right: u32, bottom: u32) -> String {
    let mut in_outer = false;
    let (mut did_left, mut did_right, mut did_bottom) = (false, false, false);
    let new: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with('[') {
                in_outer = line == "[settings.layout.gaps.outer]";
            } else if in_outer && !did_left && line.starts_with("left = ") {
                did_left = true;
                return format!("left = {left}");
            } else if in_outer && !did_right && line.starts_with("right = ") {
                did_right = true;
                return format!("right = {right}");
            } else if in_outer && !did_bottom && line.starts_with("bottom = ") {
                did_bottom = true;
                return format!("bottom = {bottom}");
            }
            line.to_string()
        })
        .collect();
    new.join("\n") + "\n"
}

/// Rift's config text with the rules written when Managr was Sidestep
/// (its bundle id, its tiles' titles, the mark on space rules) renamed.
pub fn renamed_rules(text: &str) -> String {
    text.replace("\"dev.irrg.sidestep\"", "\"dev.irrg.managr\"")
        .replace("title_substring = \"Sidestep · \"", "title_substring = \"Managr · \"")
        .replace("# sidestep: space app", SPACE_RULE)
}

/// Rift's config text with the rule for plugin tiles ("Managr · <plugin>"
/// windows): managed (they belong to a space) but floating, so each keeps the
/// size its content needs. Put just before the rule that ignores Managr's
/// rail; an older, non-floating version is upgraded. Unchanged if it's
/// already there or there's no rail rule.
pub fn with_tile_rule(text: &str) -> String {
    const RAIL: &str = "{ app_id = \"dev.irrg.managr\", manage = false },";
    const OLD: &str = "{ app_id = \"dev.irrg.managr\", title_substring = \"Managr · \", manage = true },";
    const TILE: &str = "{ app_id = \"dev.irrg.managr\", title_substring = \"Managr · \", manage = true, floating = true },";
    if text.contains(TILE) {
        return text.to_string();
    }
    if text.contains(OLD) {
        return text.replace(OLD, TILE);
    }
    let lines: Vec<String> = text
        .lines()
        .flat_map(|line| {
            if line.trim() == RAIL {
                let indent = &line[..line.len() - line.trim_start().len()];
                vec![
                    format!("{indent}# Plugin tiles: managed but floating, sized by their content (the more specific rule wins)."),
                    format!("{indent}{TILE}"),
                    line.to_string(),
                ]
            } else {
                vec![line.to_string()]
            }
        })
        .collect();
    lines.join("\n") + "\n"
}

/// Makes sure Rift tiles plugin tiles (see [`with_tile_rule`]).
pub fn ensure_tile_rule() {
    let path = rift_config();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let new = with_tile_rule(&text);
    if new != text {
        let _ = std::fs::write(&path, new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spaces(names: &[&str]) -> Vec<Space> {
        names.iter().map(|n| Space { name: n.to_string(), icon: "x".into(), apps: vec![] }).collect()
    }

    #[test]
    fn rules_from_when_managr_was_sidestep_are_renamed() {
        let old = "app_rules = [\n  { app_id = \"com.apple.Music\", workspace = 1 }, # sidestep: space app\n  { app_id = \"dev.irrg.sidestep\", title_substring = \"Sidestep · \", manage = true, floating = true },\n  { app_id = \"dev.irrg.sidestep\", manage = false },\n]\n";
        let new = renamed_rules(old);
        assert!(!new.to_lowercase().contains("sidestep"));
        assert!(new.contains("workspace = 1 }, # managr: space app"));
        // Renamed, the tile rule is the one with_tile_rule looks for.
        assert_eq!(with_tile_rule(&new), new);
        assert_eq!(renamed_rules(&new), new);
    }

    const RIFT: &str = r#"[settings]
default_workspace_count = 4
focus_follows_mouse = true
mouse_follows_focus = true
workspace_names = [
	"One",
	"Two",
]

[settings.ui.stack_line]
enabled = true
thickness = 28

[settings.layout.gaps.outer]
top = 0
left = 84

[settings.layout.gaps.inner]
left = 9

[keys]
"Alt + Z" = "toggle_space_activated"
"Alt + 1" = { switch_to_workspace = 0 }
"comb1 + 1" = { move_window_to_workspace = 0 }
"Alt + H" = { move_focus = "left" }
"#;

    #[test]
    fn rift_config_survives_odd_names_and_layouts() {
        let spaces = vec![Space { name: "Home ❤️".into(), icon: "house".into(), apps: vec!["com.apple.Music".into()] }];
        // No activation key: shortcuts still land, under [keys].
        let text = "workspace_names = []\napp_rules = [ { app_id = \"x.y\", floating = true } ]\n[keys]\n\"Alt + 9\" = { switch_to_workspace = 8 }\n";
        let out = rewrite_rift_config(text, &spaces);
        let parsed: toml::Value = toml::from_str(&out).unwrap_or_else(|e| panic!("{e}\n{out}"));
        assert_eq!(parsed["workspace_names"][0].as_str(), Some("Home ❤️"));
        let rules = parsed["app_rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2, "{out}");
        assert!(parsed["keys"].get("Alt + 1").is_some(), "{out}");
        assert!(parsed["keys"].get("Alt + 9").is_none(), "{out}");
    }

    #[test]
    fn writes_spaces_and_settings() {
        let out = rewrite_rift_config(RIFT, &spaces(&["Home", "Code"]));
        assert!(out.contains("default_workspace_count = 2"));
        assert!(out.contains("focus_follows_mouse = false"));
        assert!(out.contains("mouse_follows_focus = false"));
        assert!(out.contains("workspace_names = [\n\t\"Home\",\n\t\"Code\"\n]"));
        assert!(!out.contains("\"One\""));
        assert!(out.contains("[settings.ui.stack_line]\nenabled = false"));
        assert!(out.contains("\"Alt + 2\" = { switch_to_workspace = 1 }"));
        assert!(out.contains("\"comb1 + 2\" = { move_window_to_workspace = 1 }"));
        assert_eq!(out.matches("\"Alt + 1\"").count(), 1);
        assert!(out.contains("\"Alt + H\" = { move_focus = \"left\" }"));
    }

    #[test]
    fn the_tile_rule_goes_before_the_rail_rule_once() {
        let text = "app_rules = [\n  { app_id = \"dev.irrg.managr\", manage = false },\n]\n";
        let out = with_tile_rule(text);
        let tile = out.find("title_substring = \"Managr · \"").unwrap();
        let rail = out.find("manage = false").unwrap();
        assert!(tile < rail);
        assert!(out.contains("floating = true"));
        assert_eq!(with_tile_rule(&out), out);
        // The first, tiled version becomes the floating one.
        let old = "  { app_id = \"dev.irrg.managr\", title_substring = \"Managr · \", manage = true },\n";
        assert!(with_tile_rule(old).contains("manage = true, floating = true"));
        assert_eq!(with_tile_rule("nothing here\n"), "nothing here\n");
    }

    #[test]
    fn spaces_apps_become_app_rules_and_are_replaced() {
        let text = "app_rules = [\n  { app_id = \"dev.irrg.managr\", manage = false },\n]\n";
        let mut spaces = vec![
            Space { name: "Home".into(), icon: "house".into(), apps: vec![] },
            Space { name: "Music".into(), icon: "music".into(), apps: vec!["com.apple.Music".into()] },
        ];
        let out = rewrite_rift_config(text, &spaces);
        assert!(out.contains("{ app_id = \"com.apple.Music\", workspace = 1 }, # managr: space app"));
        assert!(out.contains("manage = false"));
        // Moved to the first space: the old rule goes, the new one comes.
        spaces[1].apps.clear();
        spaces[0].apps.push("com.apple.Music".into());
        let again = rewrite_rift_config(&out, &spaces);
        assert!(again.contains("workspace = 0 }, # managr: space app"));
        assert!(!again.contains("workspace = 1 }, # managr: space app"));
        assert_eq!(rewrite_rift_config(&again, &spaces), again);
    }

    #[test]
    fn rewriting_is_stable() {
        let s = spaces(&["Home", "Code", "Read"]);
        let once = rewrite_rift_config(RIFT, &s);
        assert_eq!(rewrite_rift_config(&once, &s), once);
    }

    #[test]
    fn left_gap_only_touches_outer() {
        let out = with_outer_gaps(RIFT, 300, 0, 0);
        assert!(out.contains("[settings.layout.gaps.outer]\ntop = 0\nleft = 300"));
        assert!(out.contains("[settings.layout.gaps.inner]\nleft = 9"));
    }

    #[test]
    fn parse_limits_and_falls_back() {
        let p = std::path::Path::new("spaces.toml");
        let many: String = (0..12).map(|i| format!("[[space]]\nname = \"S{i}\"\nicon = \"x\"\n")).collect();
        assert_eq!(parse(&many, p).len(), 9);
        assert_eq!(parse("not toml [[", p)[0].name, "Home");
        assert_eq!(parse("space = []", p)[0].name, "Home");
    }
}
