//! Spaces, Arc-style: each Rift workspace has a name and an icon, kept in
//! `~/.config/marmot/spaces.toml`. At startup marmot writes the names, the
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
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/marmot")
}

pub fn rift_config() -> PathBuf {
    dir().join("rift.toml")
}

const DEFAULT: &str = r#"# marmot spaces, in order: ⌥1 is the first, ⌥⇧1 moves the focused window there.
# icon is a Lucide icon name (https://lucide.dev/icons), or any text. marmot copies names and shortcuts into rift.toml on launch.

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
    match toml::from_str::<File>(&text) {
        Ok(f) if !f.space.is_empty() => f.space.into_iter().take(9).collect(),
        Ok(_) => toml::from_str::<File>(DEFAULT).unwrap().space,
        Err(e) => {
            eprintln!("marmot: {}: {e}", path.display());
            toml::from_str::<File>(DEFAULT).unwrap().space
        }
    }
}

/// Writes the spaces' count, names and shortcuts into Rift's config, and
/// keeps the pointer settings marmot depends on.
pub fn sync_rift_config(spaces: &[Space]) -> Result<(), String> {
    let path = rift_config();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    let names: Vec<String> = spaces.iter().map(|s| format!("\t{:?}", s.name)).collect();
    let mut in_stack_line = false;
    let workspace_key = regex::Regex::new(r#"^"(Alt|comb1) \+ \d" = .*workspace"#).unwrap();
    while let Some(line) = lines.next() {
        if line == "[settings.ui.stack_line]" {
            // marmot doesn't draw Rift's stack bar, and Rift reserves its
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
    let new = out.join("\n") + "\n";
    if new != text {
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Sets how far Rift keeps windows from the left edge (the rail's width).
/// Rift reloads its config when the file changes, so this applies live.
pub fn set_left_gap(points: u32) {
    let path = rift_config();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let mut in_outer = false;
    let mut done = false;
    let new: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with('[') {
                in_outer = line == "[settings.layout.gaps.outer]";
            } else if in_outer && !done && line.starts_with("left = ") {
                done = true;
                return format!("left = {points}");
            }
            line.to_string()
        })
        .collect();
    let new = new.join("\n") + "\n";
    if new != text {
        let _ = std::fs::write(&path, new);
    }
}
