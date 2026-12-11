//! Spaces, Arc-style: each Rift workspace has a name and an icon, kept in
//! `~/.config/sidestep/spaces.toml`. At startup Sidestep writes the names, the
//! count and the shortcuts (⌥1 is the first space, ⌥⇧1 moves a window there)
//! into its Rift config, so this file is the only one to edit.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Space {
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct File {
    space: Vec<Space>,
}

fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/sidestep")
}

pub fn rift_config() -> PathBuf {
    dir().join("rift.toml")
}

const DEFAULT: &str = r#"# sidestep spaces, in order: ⌥1 is the first, ⌥⇧1 moves the focused window there.
# icon is a Lucide icon name (https://lucide.dev/icons), or any text. Sidestep copies names and shortcuts into rift.toml on launch.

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

/// Reads spaces.toml, creating it the first time.
pub fn load() -> Vec<Space> {
    let path = dir().join("spaces.toml");
    if !path.exists() {
        let _ = std::fs::create_dir_all(dir());
        let _ = std::fs::write(&path, DEFAULT);
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT.into());
    parse(&text, &path)
}

/// Spaces from spaces.toml's text: at most nine, or the defaults when it's
/// empty or broken.
fn parse(text: &str, path: &std::path::Path) -> Vec<Space> {
    match toml::from_str::<File>(text) {
        Ok(f) if !f.space.is_empty() => f.space.into_iter().take(9).collect(),
        Ok(_) => toml::from_str::<File>(DEFAULT).unwrap().space,
        Err(e) => {
            eprintln!("sidestep: {}: {e}", path.display());
            toml::from_str::<File>(DEFAULT).unwrap().space
        }
    }
}

/// Writes the spaces' count, names and shortcuts into Rift's config, and
/// keeps the pointer settings Sidestep depends on.
pub fn sync_rift_config(spaces: &[Space]) -> Result<(), String> {
    let path = rift_config();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = rewrite_rift_config(&text, spaces);
    if new != text {
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Rift's config text with Sidestep's spaces and settings written in.
fn rewrite_rift_config(text: &str, spaces: &[Space]) -> String {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    let names: Vec<String> = spaces.iter().map(|s| format!("\t{:?}", s.name)).collect();
    let mut in_stack_line = false;
    let workspace_key = regex::Regex::new(r#"^"(Alt|comb1) \+ \d" = .*workspace"#).unwrap();
    while let Some(line) = lines.next() {
        if line == "[settings.ui.stack_line]" {
            // Sidestep doesn't draw Rift's stack bar, and Rift reserves its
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
        } else if workspace_key.is_match(line) {
            // Regenerated below, after the activation key.
        } else if line.starts_with("\"Alt + Z\" = ") {
            out.push(line.to_string());
            for i in 0..spaces.len() {
                out.push(format!("\"Alt + {}\" = {{ switch_to_workspace = {i} }}", i + 1));
            }
            for i in 0..spaces.len() {
                out.push(format!("\"comb1 + {}\" = {{ move_window_to_workspace = {i} }}", i + 1));
            }
        } else {
            out.push(line.to_string());
        }
    }
    out.join("\n") + "\n"
}

/// Sets how far Rift keeps windows from the edge the rail is on (the
/// rail's width), and the other edge to 0. Rift reloads its config when the
/// file changes, so this applies live.
pub fn set_side_gap(right: bool, points: u32) {
    let path = rift_config();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let (left, right) = if right { (0, points) } else { (points, 0) };
    let new = with_outer_gaps(&text, left, right);
    if new != text {
        let _ = std::fs::write(&path, new);
    }
}

/// Rift's config text with the outer left and right gaps set.
fn with_outer_gaps(text: &str, left: u32, right: u32) -> String {
    let mut in_outer = false;
    let (mut did_left, mut did_right) = (false, false);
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
            }
            line.to_string()
        })
        .collect();
    new.join("\n") + "\n"
}

/// Rift's config text with the rule that lets Rift tile plugin tiles
/// ("Sidestep · <plugin>" windows), put just before the rule that ignores
/// Sidestep's rail. Unchanged if it's already there or there's no rail rule.
pub fn with_tile_rule(text: &str) -> String {
    const RAIL: &str = "{ app_id = \"dev.irrg.sidestep\", manage = false },";
    const TILE: &str = "{ app_id = \"dev.irrg.sidestep\", title_substring = \"Sidestep · \", manage = true },";
    if text.contains(TILE) {
        return text.to_string();
    }
    let lines: Vec<String> = text
        .lines()
        .flat_map(|line| {
            if line.trim() == RAIL {
                let indent = &line[..line.len() - line.trim_start().len()];
                vec![
                    format!("{indent}# Plugin tiles: tiled like app windows (the more specific rule wins)."),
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
        names.iter().map(|n| Space { name: n.to_string(), icon: "x".into() }).collect()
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
        let text = "app_rules = [\n  { app_id = \"dev.irrg.sidestep\", manage = false },\n]\n";
        let out = with_tile_rule(text);
        let tile = out.find("title_substring = \"Sidestep · \"").unwrap();
        let rail = out.find("manage = false").unwrap();
        assert!(tile < rail);
        assert_eq!(with_tile_rule(&out), out);
        assert_eq!(with_tile_rule("nothing here\n"), "nothing here\n");
    }

    #[test]
    fn rewriting_is_stable() {
        let s = spaces(&["Home", "Code", "Read"]);
        let once = rewrite_rift_config(RIFT, &s);
        assert_eq!(rewrite_rift_config(&once, &s), once);
    }

    #[test]
    fn left_gap_only_touches_outer() {
        let out = with_outer_gaps(RIFT, 300, 0);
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
