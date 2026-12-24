//! `Managr check <theme.json>` checks a theme file instead (theme.rs:
//! unknown keys, bad colours, references to nothing), without running
//! anything.
//!
//! `Managr check <mod folder> [--place rail|section|popover|tile|surface] [--props <json>] [--wait <ms>] [--theme <name|file.json>] [--appearance light|dark] [--shot <file.png> [--size <w>x<h>]]`: checks a
//! mod the way Managr would load it, without Managr running. First its
//! `mod.json` (the rules mods/manifest.rs reads it by) and files, then the
//! mod itself on herdr's runtime, with the `managr` module, rendered once in
//! a hidden window. Exits 0 when it passes; else 1 with each error (file,
//! line where known, message) on stderr. 2 for a wrong command line.
//!
//! `--wait <ms>` (at most MAX_WAIT): then the mod is loaded again, drawn,
//! left to run that long (its first async reads settle: facts answer with
//! samples, mods::host SAMPLED) and drawn again; a view that throws then
//! fails the check, and what it describes is printed, so an agent sees the
//! card filled in. Mods it embeds with `Mod()` are drawn then too (embed.rs),
//! each as the checked one is: the inert module, its own throwaway store, a
//! scratch copy when it may not be written to, every mod on; built-ins only,
//! unless the checked mod is in your mods folder (mods::dir). Each is printed
//! after it, and one that fails fails the check.
//!
//! `--theme <name>` checks under that theme instead of Managr's own: one
//! that ships (`loud`) or one of yours in `~/.config/managr/themes`, by
//! name, or a theme file by its path. A theme that can't be used fails the
//! check. `--appearance light|dark` picks the side (dark by default).
//! `--shot <file.png>` also draws the mod, after the wait, into a PNG
//! (GPUI's render-to-image, as `managr shot`): the hidden window is
//! `--size` (default 320x240) points. A tile given `--size` gets that size
//! in its props, as a tile that has settled does (without it, 468 × 0, as
//! a tile that's opening).
//!
//! A check runs the mod's code, so it's kept from the world: `checking()` is
//! true, every host verb that acts (scripts, windows, surfaces, settings,
//! requests, helpers) does nothing and warns, reads of Managr's state
//! answer as a fresh Managr's (settings are the schema's defaults), and the
//! mod's storage is a throwaway file. Nothing reads or writes settings.json
//! or state.json, and nothing asks macOS for a permission. (herdr's runtime
//! writes `gpui-kit.d.ts` and `jsconfig.json` into the mod's folder on load,
//! as it does in Managr, unless they're already there and current. A mod
//! inside an app, such as Managr.app's built-ins, is checked from a copy, so
//! a check never writes into a signed bundle.) A check that hasn't finished
//! in 20 seconds (a mod that loops for ever) fails.

use std::path::{Path, PathBuf};

use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};

use crate::mods;

/// How long a check may take before it fails.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

const USAGE: &str = "usage: Managr check <mod folder> [--place rail|section|popover|tile|surface] [--props <json object>] [--wait <ms>]\n                    [--theme <name|file.json>] [--appearance light|dark] [--shot <file.png> [--size <w>x<h>]]\n       Managr check <theme.json>";

/// The longest `--wait`, in milliseconds.
const MAX_WAIT: u64 = 5000;

/// What `props()` says in each place, as Managr gives it (mods/README.md,
/// "props() in each place").
fn props(place: &str, title: &str) -> serde_json::Value {
    match place {
        "rail" => serde_json::json!({ "place": "rail", "size": "icon", "width": 40, "height": 40, "icon": { "size": 32, "radius": 7, "inset": 4 } }),
        "tile" => serde_json::json!({ "place": "tile", "size": "card", "width": 468, "height": 0, "title": title }),
        // A section of the rail on the left at the standard icon size, as
        // the rail gives it (mods/rail/rail.js, renderList).
        "section" => serde_json::json!({
            "place": "section", "width": 62, "length": null, "icon": 40, "side": "left", "small": "row",
            "frame": { "x": 0, "y": 100, "width": 62, "height": 600 }, "rail": { "x": 0, "y": 100, "width": 62, "height": 600 },
        }),
        "surface" => serde_json::json!({ "place": "surface", "size": "card", "width": 320, "height": 240, "surface": 0 }),
        _ => serde_json::json!({ "place": "popover", "size": "card", "width": 276, "height": 0 }),
    }
}

/// What the command line asks for (after `check`).
#[derive(Debug, PartialEq)]
struct Args {
    folder: PathBuf,
    /// Empty: a tile for a launchable mod, a section for one with a
    /// `length`, else a popover.
    place: String,
    /// Merged over the place's props (`--props '{"name": "Music"}'`).
    props: serde_json::Map<String, serde_json::Value>,
    /// `--wait`: how long to let it run before drawing it again (0: once).
    wait: u64,
    /// `--theme`: a theme's name or file, in place of Managr's own.
    theme: Option<String>,
    /// `--appearance`: true for dark (the default), false for light.
    dark: bool,
    /// `--shot`: where to save a picture of the mod after the wait.
    shot: Option<PathBuf>,
    /// `--size`: the check's window, in points (SIZE when not given). A
    /// tile's props then have its size, as a settled tile's do.
    size: Option<(f32, f32)>,
}

/// The check's window when `--size` doesn't say.
const SIZE: (f32, f32) = (320., 240.);

fn parse(args: &[String]) -> Result<Args, String> {
    let (mut folder, mut place, mut props, mut wait) = (None, None, serde_json::Map::new(), 0);
    let (mut theme, mut dark, mut shot, mut size) = (None, true, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--place" => match it.next().map(String::as_str) {
                Some(p @ ("rail" | "section" | "popover" | "tile" | "surface")) => place = Some(p.to_string()),
                _ => return Err("--place takes rail, section, popover, tile or surface".into()),
            },
            "--props" => match it.next().map(|p| serde_json::from_str::<serde_json::Value>(p)) {
                Some(Ok(serde_json::Value::Object(o))) => props = o,
                _ => return Err("--props takes a JSON object, such as '{\"name\": \"Music\"}'".into()),
            },
            "--wait" => match it.next().map(|w| w.parse::<u64>()) {
                Some(Ok(ms)) if ms <= MAX_WAIT => wait = ms,
                _ => return Err(format!("--wait takes milliseconds, at most {MAX_WAIT}, such as --wait 1000")),
            },
            "--theme" => match it.next() {
                Some(t) if !t.is_empty() && !t.starts_with('-') => theme = Some(t.clone()),
                _ => return Err("--theme takes a theme's name, such as loud, or a theme file".into()),
            },
            "--appearance" => match it.next().map(String::as_str) {
                Some("light") => dark = false,
                Some("dark") => dark = true,
                _ => return Err("--appearance takes light or dark".into()),
            },
            "--shot" => match it.next() {
                Some(f) if f.ends_with(".png") => shot = Some(PathBuf::from(f)),
                _ => return Err("--shot takes a .png file to write".into()),
            },
            "--size" => match it.next().and_then(|s| s.split_once('x')).map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())) {
                Some((Ok(w), Ok(h))) if (40. ..=4000.).contains(&w) && (40. ..=4000.).contains(&h) => size = Some((w, h)),
                _ => return Err("--size takes <width>x<height> in points, each 40 to 4000, such as 1200x900".into()),
            },
            f if !f.starts_with('-') && folder.is_none() => folder = Some(PathBuf::from(f)),
            other => return Err(format!("unexpected {other:?}")),
        }
    }
    let folder = folder.ok_or("which mod folder?")?;
    if size.is_some() && shot.is_none() {
        return Err("--size is for --shot".into());
    }
    Ok(Args { folder, place: place.unwrap_or_default(), props, wait, theme, dark, shot, size })
}

/// `Managr check <theme.json>`: the theme's unknown keys, bad colours and
/// references to nothing (theme.rs), as Managr would find them reading it
/// over its own. Exits 0 when Managr would use it.
fn check_theme(file: &Path) -> i32 {
    let (errors, warnings) = crate::theme::check_file(file);
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    if !errors.is_empty() {
        return fail(file, &errors);
    }
    println!("check passed: {} (a theme)", file.display());
    0
}

fn fail(folder: &Path, errors: &[String]) -> i32 {
    for e in errors {
        eprintln!("{e}");
    }
    eprintln!("\ncheck failed: {}", folder.display());
    1
}

/// Runs `Managr check …` and returns the exit status (the render step exits
/// the process itself, from inside GPUI's loop).
pub fn run(args: &[String]) -> i32 {
    // A theme file: checked as Managr would read it, nothing run.
    if let [file] = args
        && file.ends_with(".json")
    {
        return check_theme(Path::new(file));
    }
    let Args { folder, place, props: extra, wait, theme, dark, shot, size } = match parse(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Managr check: {e}\n{USAGE}");
            return 2;
        }
    };
    let Ok(folder) = std::fs::canonicalize(&folder) else {
        return fail(&folder, &[format!("{}: no such folder", folder.display())]);
    };
    if !folder.is_dir() {
        return fail(&folder, &[format!("{}: not a folder (give the mod's folder, not a file in it)", folder.display())]);
    }
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // A built-in mod (the repo's or the app's) may declare capabilities
    // without a why; anywhere else it's one of yours.
    let builtin = std::fs::canonicalize(mods::builtin_dir()).ok();
    let yours = !builtin.is_some_and(|b| folder.parent() == Some(b.as_path()));
    // The theme to check under, before anything reads one.
    if let Some(name) = &theme
        && let Err(e) = crate::theme::use_for_check(name)
    {
        return fail(&folder, &[e]);
    }
    crate::palette::set_dark(dark);
    let manifest = match mods::check_files(&folder, yours) {
        Ok(m) => m,
        Err(errors) => return fail(&folder, &errors),
    };
    // Its app id, beside the mods there are.
    if yours && let Some(other) = mods::id_clash(&name) {
        return fail(&folder, &[mods::id_clash_message(&name, &other)]);
    }
    // Colours, sizes, radii and fonts of its own (mods/literals.rs).
    for warning in mods::literal_styles(&folder) {
        eprintln!("warning: {warning}");
    }
    if !folder.join("main.js").is_file() {
        let why = if manifest.get("stack").is_some() { "a stack: check each mod in it on its own" } else { "a service, which draws nothing" };
        println!("check passed: {} (mod.json only: {why})", folder.display());
        return 0;
    }
    let title = manifest.get("title").and_then(|t| t.as_str()).unwrap_or(&name).to_string();
    let place = if place.is_empty() {
        if manifest.get("launch").and_then(|l| l.as_bool()) == Some(true) {
            "tile".to_string()
        } else if manifest.get("length").is_some() {
            "section".to_string()
        } else {
            "popover".to_string()
        }
    } else {
        place
    };
    let mut props = props(&place, &title);
    if let Some(p) = props.as_object_mut() {
        // A tile drawn at a size: as the window is once it has settled.
        if place == "tile"
            && let Some((w, h)) = size
        {
            p.insert("width".into(), w.into());
            p.insert("height".into(), h.into());
        }
        if place == "section"
            && let Some(len) = manifest.get("length")
        {
            p.insert("length".into(), len.clone());
        }
        p.extend(extra);
        // A popover for a sampled app by its name is that app's, as the
        // rail would open it: `{ "name": "Music" }` gets Music's bundle.
        if place == "popover"
            && !p.contains_key("bundle")
            && !p.contains_key("item")
            && let Some(bundle) = p.get("name").and_then(|n| n.as_str()).and_then(mods::sample_bundle)
        {
            p.insert("bundle".into(), bundle.into());
        }
    }
    // The mod's storage, for this check only, and the copy it runs from
    // when it's inside an app.
    let scratch = std::env::temp_dir().join(format!("managr-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    if let Err(e) = std::fs::create_dir_all(&scratch) {
        return fail(&folder, &[format!("cannot make {}: {e}", scratch.display())]);
    }
    let shown = folder.clone();
    let folder = match prepared(&folder, &scratch.join(&name)) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&scratch);
            return fail(&shown, &[e]);
        }
    };
    let _ = SCRATCH.set(scratch.clone());
    let reads_yours = mods::in_your_mods(&shown);
    render(folder, shown, name, props, scratch, reads_yours, wait, Shot { file: shot, size: size.unwrap_or(SIZE), tile: place == "tile" })
}

/// The check's scratch folder, once it's made: storage, and copies.
static SCRATCH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The folder a mod is checked from: its own, or a copy at `copy` when a
/// check may not write into it. A mod that imports `managr/ui` gets the
/// copy it would get when it loads: in place when it's one of yours, else
/// (Managr writes into no other folder) in the scratch copy. A mod inside
/// an app is always copied: nothing may be written into a signed bundle.
fn prepared(folder: &Path, copy: &Path) -> Result<PathBuf, String> {
    let ui_elsewhere = mods::imports_ui(folder) && !mods::in_your_mods(folder);
    let folder = if in_app(folder) || ui_elsewhere {
        if !copy.is_dir() {
            mods::copy_dir(folder, copy).map_err(|e| format!("cannot copy {} to check: {e}", folder.display()))?;
        }
        copy.to_path_buf()
    } else {
        folder.to_path_buf()
    };
    mods::place_ui(&folder)?;
    Ok(folder)
}

/// A mod embedded (`Mod()`) in the checked one: the folder it's checked
/// from and its throwaway store, both as the checked mod's are. Built-ins
/// only, unless the checked mod is one of yours (mods::dir in a check).
pub fn embedded(name: &str, key: &str) -> Result<(PathBuf, PathBuf), String> {
    let scratch = SCRATCH.get().ok_or("not checking")?;
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        return Err(format!("{name:?} isn't a mod's name"));
    }
    let folder = mods::dir(name);
    if !folder.join("main.js").is_file() {
        return Err(format!("no mod called {name} to embed"));
    }
    let safe: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let folder = prepared(&folder, &scratch.join("embedded").join(name))?;
    Ok((folder, scratch.join(format!("embedded-{safe}.json"))))
}

/// `--shot` and `--size`.
struct Shot {
    file: Option<PathBuf>,
    size: (f32, f32),
    /// A tile: drawn on the window's fill, as a tile draws it.
    tile: bool,
}

/// Whether a folder is inside an app bundle (`….app/Contents/…`), where
/// nothing may be written: the seal would break.
fn in_app(folder: &Path) -> bool {
    folder.ancestors().any(|a| a.extension().is_some_and(|e| e == "app") && folder.starts_with(a.join("Contents")))
}

/// Loads the mod and renders it once in a hidden window, then exits.
/// `shown` is the folder as asked for, for what the check prints (`folder`
/// may be a copy of it).
#[allow(clippy::too_many_arguments)]
fn render(folder: PathBuf, shown: PathBuf, name: String, props: serde_json::Value, scratch: PathBuf, reads_yours: bool, wait: u64, shot: Shot) -> ! {
    mods::start_checking(reads_yours);
    // A mod that never returns (a loop at the top level or in render).
    std::thread::spawn(move || {
        std::thread::sleep(TIMEOUT);
        eprintln!("the mod didn't finish loading and rendering within {} seconds (a loop that never ends?)", TIMEOUT.as_secs());
        std::process::exit(1);
    });
    let store = scratch.join("storage.json");
    gpui_platform::application()
        // No Dock icon, no menu bar, never frontmost.
        .with_activation_policy(gpui::ActivationPolicy::Prohibited)
        .with_assets(crate::assets::Assets)
        .run(move |cx| {
            type LiveCheck = (gpui::AnyWindowHandle, gpui::Entity<herdr_shell::ShellRoot>, std::rc::Rc<herdr_shell::ShellRuntime>);
            let result = (|| -> Result<Option<LiveCheck>, String> {
                herdr_shell::init(cx);
                mods::apply_theme(cx);
                let runtime = herdr_shell::ShellRuntime::new_with_components(cx, crate::embed::components()).map_err(|e| format!("{e:#}"))?;
                // Embedded mods load on it too (embed.rs).
                mods::share_runtime(runtime.clone());
                let policy = |props: serde_json::Value| mods::check_policy(&name, &folder, props, &store).map_err(|e| e.to_string());
                herdr_shell::policy::set_default(policy(props.clone())?);
                let options = WindowOptions {
                    show: false,
                    focus: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(shot.size.0), px(shot.size.1)), cx))),
                    ..Default::default()
                };
                // Untyped: the check, then the live pass, each replace its root view.
                let window: gpui::AnyWindowHandle = cx.open_window(options, |_, cx| cx.new(|_| gpui::Empty)).map_err(|e| format!("{e:#}"))?.into();
                window
                    .update(cx, |_, window, cx| runtime.check(&folder, window, cx))
                    .map_err(|e| format!("{e:#}"))?
                    .map_err(|e| format!("{e:#}"))?;
                if wait == 0 && shot.file.is_none() {
                    return Ok(None);
                }
                // Again, live this time: loaded, drawn, left to run. Under
                // its own policy again: the mods it embeds set theirs.
                herdr_shell::policy::set_default(policy(props)?);
                let root = window
                    .update(cx, |_, window, cx| -> Result<_, String> {
                        let root = runtime.try_load(&folder, window, cx).map_err(|e| format!("{e:#}"))?;
                        let shown = root.clone();
                        let tile = shot.tile;
                        window.replace_root(cx, move |_, _| Live(shown, tile));
                        window.draw(cx).clear(cx);
                        Ok(root)
                    })
                    .map_err(|e| format!("{e:#}"))??;
                Ok(Some((window, root, runtime)))
            })();
            let (window, root, runtime) = match result {
                Ok(None) => finish(&scratch, &shown, Ok(None)),
                Ok(Some(live)) => live,
                Err(e) => finish(&scratch, &shown, Err(e)),
            };
            cx.spawn(async move |cx| {
                // Embedded mods load after the frame that first shows them,
                // and draw the frame after: drawn until every level is in,
                // before the wait (so their reads settle in it) and after.
                draw_until_embedded_load(window, cx);
                cx.background_executor().timer(std::time::Duration::from_millis(wait)).await;
                draw_until_embedded_load(window, cx);
                let settled = window
                    .update(cx, |_, window, cx| {
                        cx.refresh_windows();
                        window.draw(cx).clear(cx);
                        settled(&root, cx).and_then(|tree| with_embedded(tree, cx))
                    })
                    .map_err(|e| format!("{e:#}"))
                    .and_then(|r| r);
                // The picture, once it has drawn what it describes.
                let settled = match (settled, &shot.file) {
                    (Ok(tree), Some(file)) => cx
                        .update(|cx| window.render_current_to_image(cx))
                        .map_err(|e| format!("cannot draw the shot: {e:#}"))
                        .and_then(|image| crate::shot::png(&image))
                        .and_then(|bytes| crate::shot::save(file, &bytes))
                        .map(|()| {
                            println!("shot: {}", std::fs::canonicalize(file).unwrap_or_else(|_| file.clone()).display());
                            tree
                        }),
                    (other, _) => other,
                };
                drop(runtime);
                finish(&scratch, &shown, settled.map(|tree| Some((wait, tree))));
            })
            .detach();
        });
    unreachable!("the check exits from inside GPUI's loop")
}

/// Shows the live mod in the check's window: a tile's on its fill, as
/// tile.rs draws it.
struct Live(gpui::Entity<herdr_shell::ShellRoot>, bool);

impl gpui::Render for Live {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::{IntoElement, ParentElement, Styled};
        if !self.1 {
            return self.0.clone().into_any_element();
        }
        let p = crate::palette::p();
        gpui::div().size_full().flex().flex_col().bg(p.surface).text_color(p.fg).child(gpui::div().flex_1().min_h_0().child(self.0.clone())).into_any_element()
    }
}

/// What the live mod describes once it has run, or why its view failed.
fn settled(root: &gpui::Entity<herdr_shell::ShellRoot>, cx: &gpui::App) -> Result<String, String> {
    let view = root.read(cx).content().clone().downcast::<herdr_shell::ScriptView>().map_err(|_| "the mod didn't load as a view".to_string())?;
    let view = view.read(cx);
    if let Some(e) = view.build_error() {
        return Err(format!("after the wait, the view threw: {e}"));
    }
    view.snapshot().map(|s| s.debug_tree()).ok_or_else(|| "after the wait, the view had drawn nothing".to_string())
}

/// Draws the check's window again while that loads more embedded mods
/// (one level of `Mod()` a draw), at most EMBED_DEPTH times.
fn draw_until_embedded_load(window: gpui::AnyWindowHandle, cx: &mut gpui::AsyncApp) {
    let mut seen = crate::embed::checked().len();
    for _ in 0..EMBED_DEPTH {
        let drew = window.update(cx, |_, window, cx| {
            cx.refresh_windows();
            window.draw(cx).clear(cx);
        });
        let now = crate::embed::checked().len();
        if drew.is_err() || now == seen {
            break;
        }
        seen = now;
    }
}

/// How deep embedded mods are drawn in a check: the rail, a section, an
/// app's rail mod, and what that embeds.
const EMBED_DEPTH: usize = 6;

/// The checked mod's tree, then each mod it embeds that has drawn (by
/// key, in order), or why one didn't load or draw.
fn with_embedded(tree: String, cx: &gpui::App) -> Result<String, String> {
    let mut out = tree;
    for (name, key, root) in crate::embed::checked() {
        let drawn = root.and_then(|r| settled(&r, cx)).map_err(|e| format!("embedded mod {name} ({key}): {e}"))?;
        out.push_str(&format!("\nembedded {name} ({key}):\n{}", drawn.trim_end()));
    }
    Ok(out)
}

/// Clears the scratch folder, says how the check went, and exits.
fn finish(scratch: &Path, shown: &Path, result: Result<Option<(u64, String)>, String>) -> ! {
    let _ = std::fs::remove_dir_all(scratch);
    let status = match result {
        Ok(tree) => {
            if let Some((wait, tree)) = tree {
                println!("after {wait} ms (facts are samples, marked sample: true):\n{}", tree.trim_end());
            }
            println!("check passed: {}", shown.display());
            0
        }
        Err(e) => fail(shown, &[e]),
    };
    std::process::exit(status);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_command_line_takes_a_folder_and_a_place() {
        assert_eq!(
            parse(&args(&["m"])).unwrap(),
            Args { folder: PathBuf::from("m"), place: String::new(), props: Default::default(), wait: 0, theme: None, dark: true, shot: None, size: None }
        );
        assert_eq!(parse(&args(&["m", "--theme", "loud"])).unwrap().theme.as_deref(), Some("loud"));
        assert!(parse(&args(&["m", "--theme"])).is_err());
        assert!(!parse(&args(&["m", "--appearance", "light"])).unwrap().dark);
        assert!(parse(&args(&["m", "--appearance", "dusk"])).is_err());
        let s = parse(&args(&["m", "--shot", "a.png", "--size", "1200x900"])).unwrap();
        assert_eq!((s.shot, s.size), (Some(PathBuf::from("a.png")), Some((1200., 900.))));
        assert!(parse(&args(&["m", "--shot", "a.jpg"])).is_err());
        assert!(parse(&args(&["m", "--size", "100x100"])).is_err());
        assert!(parse(&args(&["m", "--shot", "a.png", "--size", "big"])).is_err());
        assert_eq!(parse(&args(&["m", "--wait", "1500"])).unwrap().wait, 1500);
        assert_eq!(parse(&args(&["m", "--wait", "5000"])).unwrap().wait, 5000);
        assert!(parse(&args(&["m", "--wait", "5001"])).is_err());
        assert!(parse(&args(&["m", "--wait", "soon"])).is_err());
        assert!(parse(&args(&["m", "--wait"])).is_err());
        assert_eq!(parse(&args(&["m", "--place", "rail"])).unwrap().place, "rail");
        assert_eq!(parse(&args(&["m", "--place", "section"])).unwrap().place, "section");
        assert_eq!(parse(&args(&["m", "--props", r#"{"name":"Music"}"#])).unwrap().props["name"], "Music");
        assert!(parse(&args(&["m", "--props", "[1]"])).is_err());
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["m", "n"])).is_err());
        assert!(parse(&args(&["m", "--place", "dock"])).is_err());
        assert!(parse(&args(&["--force"])).is_err());
    }

    #[test]
    fn a_mod_inside_an_app_is_checked_from_a_copy() {
        assert!(in_app(Path::new("/Applications/Managr.app/Contents/Resources/mods/rail")));
        assert!(!in_app(Path::new("/Users/me/.config/managr/mods/clock")));
        assert!(!in_app(Path::new("/Users/me/src/managr/mods/rail")));
        assert!(!in_app(Path::new("/Users/me/odd.app")));
    }

    #[test]
    fn props_match_each_place() {
        assert_eq!(props("rail", "x")["size"], "icon");
        assert_eq!(props("tile", "Clock")["title"], "Clock");
        assert_eq!(props("section", "x")["place"], "section");
        assert_eq!(props("", "x")["place"], "popover");
    }
}
