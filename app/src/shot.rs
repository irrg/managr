//! `managr shot [file.png] [--mod <name>]`: a PNG of what Managr draws, the
//! rail and any open pop-up (a popover, a menu) laid out as on screen, or
//! one mod's window alone.
//!
//! Managr draws each of its windows again into an image (GPUI's
//! render-to-image, as `herdr-app shot` does): nothing is read from the
//! screen, so it needs no Screen Recording permission, and it shows only
//! Managr's own windows, never what's under or over them.
//!
//! Tiles are processes of their own, so `--mod <name>` for a tile asks the
//! tile: each tile, once open, connects to Managr's socket (broker.rs),
//! checks that Managr's own program is on the other end, and offers
//! (`{"op":"tileShots","mod":…}`); Managr checks the tile is one it made,
//! for that mod (peer::tile_of), and keeps the connection. When no window
//! of Managr's own is that mod's, Managr asks the tile, which draws its
//! window with the same render-to-image and answers with the PNG.
//!
//! The command asks the running Managr over the bus socket
//! (`{"op":"shot","mod":…}`); Managr answers only its own program, signed
//! like itself (broker::caller_is_managr), with the PNG in the answer. The
//! command writes the file itself, so Managr never writes where a caller
//! says.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine;
use gpui::App;
use image::{ImageEncoder, RgbaImage};
use serde_json::{Value, json};

use crate::{pin, surface};

/// How long the command waits for Managr's answer.
const WAIT: Duration = Duration::from_secs(20);

const USAGE: &str = "usage: managr shot [file.png] [--mod <name>]

Saves a PNG of what Managr draws (the rail and any open popover or menu, as
on screen; with --mod, only that mod's window) and prints its absolute path.
Default file: managr-shot.png in the current folder. Managr must be running. A tile (its own app) is in it with --mod <name>.
Off until you turn on \"Let agents take pictures\" in Preferences › Write Mods with AI.";

/// The setting in Managr's own block that lets the `managr` command take
/// shots: off unless it's `true`.
pub const SETTING: &str = "allowShots";

/// What a refused shot says when shots are off.
pub const OFF: &str = "shots are off. Turn on \"Let agents take pictures\" in Managr's Preferences › Write Mods with AI (installing the Agent Skill or the managr command there turns it on too)";

/// What the bus does with a shot from the managr command (pid `pid`, run
/// from `app`): refuses it while shots are off, else asks for it; logged
/// either way (each line's caller written with {:?}, so nothing in it can
/// forge a line).
pub fn serve_command(msg: &Value, pid: i32, app: Option<String>, allowed: bool, ask: impl FnOnce(&Value) -> Value) -> (Value, String) {
    let from = format!("pid {pid}{}", app.map(|a| format!(", run from {a:?}")).unwrap_or_default());
    if !allowed {
        return (json!({ "error": OFF }), format!("managr: refused a shot from the managr command ({from}): shots are off"));
    }
    let answer = ask(msg);
    let line = match answer.get("error") {
        None => {
            let windows: Vec<&str> = answer["windows"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            format!("managr: served a shot of {windows:?} to the managr command ({from})")
        }
        Some(e) => format!("managr: couldn't take a shot for the managr command ({from}): {e}"),
    };
    (answer, line)
}

/// Whether `managr shot` is answered: `managr.allowShots` is `true`.
pub fn allowed() -> bool {
    on(crate::settings::get("managr", SETTING).as_ref())
}

fn on(value: Option<&Value>) -> bool {
    value == Some(&Value::Bool(true))
}

/// Turns shots on or off (Preferences, and its installs).
pub fn set_allowed(on: bool) -> Result<(), String> {
    crate::settings::try_set("managr", SETTING, Value::Bool(on))?;
    eprintln!("managr: shots turned {} from Preferences", if on { "on" } else { "off" });
    Ok(())
}

/// The record in state.json that the switch to shots being off was made.
const MIGRATED: &str = "shots_setting";

/// Once, at launch, for installs from before shots were off by default:
/// when the Agent Skill or the `managr` command is already installed (the
/// opt-in to the AI loop, as installing them is now) and the setting isn't
/// set, shots stay on. Otherwise they start off. Recorded in state.json,
/// so turning them off later sticks.
pub fn migrate() {
    if crate::state::get(MIGRATED).is_some() {
        return;
    }
    let home = crate::install::home();
    if let Some(why) = keep_on(crate::settings::get("managr", SETTING).as_ref(), &home) {
        match crate::settings::try_set("managr", SETTING, Value::Bool(true)) {
            Ok(()) => eprintln!("managr: shots stay on ({why}); turn them off in Preferences › Write Mods with AI"),
            Err(e) => {
                eprintln!("managr: cannot keep shots on: {e}");
                return;
            }
        }
    }
    crate::state::set(MIGRATED, Value::Bool(true));
}

/// Why an install from before keeps shots on, if it does: the setting
/// unset and the skill or the command installed by Managr.
fn keep_on(setting: Option<&Value>, home: &Path) -> Option<&'static str> {
    if setting.is_some_and(|v| !v.is_null()) {
        return None;
    }
    crate::install::agent_loop_installed(home)
}

/// A shot asked for over the bus, answered on the UI thread.
pub struct Request {
    /// Only this mod's window.
    pub only: Option<String>,
    pub reply: std::sync::mpsc::Sender<Value>,
}

fn queue() -> &'static (async_channel::Sender<Request>, async_channel::Receiver<Request>) {
    static Q: OnceLock<(async_channel::Sender<Request>, async_channel::Receiver<Request>)> = OnceLock::new();
    Q.get_or_init(async_channel::unbounded)
}

/// In Managr, at launch: takes shots as they're asked for.
pub fn serve(cx: &mut App) {
    let rx = queue().1.clone();
    cx.spawn(async move |cx| {
        while let Ok(r) = rx.recv().await {
            let answer = cx.update(|cx| take(r.only.as_deref(), cx));
            let _ = r.reply.send(answer);
        }
    })
    .detach();
}

/// From the bus's thread: asks the UI thread for a shot and waits for it;
/// for one mod that has no window of Managr's, asks its tile.
pub fn ask(msg: &Value) -> Value {
    let only = match msg.get("mod") {
        None | Some(Value::Null) => None,
        // A mod's name: no control characters (it goes into the log).
        Some(Value::String(m)) if !m.is_empty() && !m.chars().any(char::is_control) && m.len() <= 128 => Some(m.clone()),
        Some(_) => return json!({ "error": "mod is a mod's name" }),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    if queue().0.send_blocking(Request { only: only.clone(), reply: tx }).is_err() {
        return json!({ "error": "Managr can't take shots now" });
    }
    let answer = rx.recv_timeout(WAIT - Duration::from_secs(10)).unwrap_or_else(|_| json!({ "error": "Managr didn't draw in time" }));
    match only {
        Some(m) if answer.get("error").is_some() => match from_tile(&m) {
            Ok(a) => a,
            Err(None) => answer,
            Err(Some(e)) => json!({ "error": format!("{} (its tile: {e})", answer["error"].as_str().unwrap_or_default()) }),
        },
        _ => answer,
    }
}

/// The tiles that offered to draw themselves, by tile id (broker::tile_id),
/// each with its connection to Managr's socket.
static TILES: std::sync::Mutex<Option<std::collections::HashMap<String, std::os::unix::net::UnixStream>>> = std::sync::Mutex::new(None);

/// How long Managr waits for a tile's picture.
const TILE_WAIT: Duration = Duration::from_secs(5);

/// The longest answer Managr reads from a tile, in bytes.
const TILE_MAX: u64 = 64 << 20;

/// The mod a tile's line offers shots of, if it's such an offer.
pub fn offered(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    (v.get("op")?.as_str()? == "tileShots").then(|| v.get("mod")?.as_str().map(String::from))?
}

/// Keeps a tile's connection (its id checked by the caller), replacing an
/// older one of the same tile.
pub fn keep_tile(tile: String, stream: std::os::unix::net::UnixStream) {
    TILES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(tile, stream);
}

/// Mod `name`'s tile's picture. Err(None): no tile of it offered.
fn from_tile(name: &str) -> Result<Value, Option<String>> {
    let id = crate::broker::tile_id(name);
    let mut tiles = TILES.lock().unwrap_or_else(|e| e.into_inner());
    let stream = tiles.get_or_insert_default().get(&id).ok_or(None)?;
    let got = (|| -> Result<Value, String> {
        stream.set_read_timeout(Some(TILE_WAIT)).map_err(|e| e.to_string())?;
        let mut writer = stream;
        writeln!(writer, "{}", json!({ "op": "shot" })).map_err(|e| e.to_string())?;
        // At most TILE_MAX: a tile's answer can't grow Managr without bound.
        let mut line = String::new();
        BufReader::new(std::io::Read::take(stream, TILE_MAX)).read_line(&mut line).map_err(|e| e.to_string())?;
        if line.is_empty() {
            return Err("it has closed".into());
        }
        if !line.ends_with('\n') {
            return Err("its picture was too big".into());
        }
        serde_json::from_str::<Value>(&line).map_err(|e| e.to_string())
    })();
    match got {
        // A closed or stuck tile is forgotten; it offers again when it can.
        Err(e) => {
            tiles.get_or_insert_default().remove(&id);
            Err(Some(e))
        }
        Ok(answer) if answer.get("error").is_some() => Err(Some(answer["error"].as_str().unwrap_or("it refused").to_string())),
        Ok(answer) => {
            png_from(&answer).map_err(Some)?;
            Ok(json!({ "ok": true, "png": answer["png"], "width": answer["width"], "height": answer["height"], "windows": [format!("{name} (tile)")] }))
        }
    }
}

/// In a tile: offers Managr to draw `window` for `managr shot --mod`, over
/// a connection to Managr's socket, made again whenever Managr restarts.
pub fn serve_tile(plugin: String, window: gpui::AnyWindowHandle, cx: &mut App) {
    let (tx, rx) = async_channel::unbounded::<std::sync::mpsc::Sender<Value>>();
    std::thread::spawn(move || {
        loop {
            if let Ok(stream) = crate::broker::managr_for_shots() {
                let _ = offer(stream, &plugin, &tx);
            }
            if tx.is_closed() {
                return;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    cx.spawn(async move |cx| {
        while let Ok(reply) = rx.recv().await {
            let answer = cx.update(|cx| own(window, cx));
            let _ = reply.send(answer);
        }
    })
    .detach();
}

/// Offers, then answers Managr's asks until the connection ends.
fn offer(stream: std::os::unix::net::UnixStream, plugin: &str, ui: &async_channel::Sender<std::sync::mpsc::Sender<Value>>) -> Result<(), String> {
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(writer, "{}", json!({ "op": "tileShots", "mod": plugin })).map_err(|e| e.to_string())?;
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let asked: Value = serde_json::from_str(&line).unwrap_or_default();
        let answer = if asked.get("op").and_then(Value::as_str) == Some("shot") {
            let (tx, rx) = std::sync::mpsc::channel();
            ui.send_blocking(tx).map_err(|e| e.to_string())?;
            rx.recv_timeout(TILE_WAIT).unwrap_or_else(|_| json!({ "error": "the tile didn't draw in time" }))
        } else {
            json!({ "error": "a tile only draws itself" })
        };
        writeln!(writer, "{answer}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A tile's own window, as a PNG answer.
fn own(window: gpui::AnyWindowHandle, cx: &mut App) -> Value {
    match window.render_current_to_image(cx) {
        Ok(image) => match png(&image) {
            Ok(bytes) => json!({
                "ok": true,
                "png": base64::engine::general_purpose::STANDARD.encode(bytes),
                "width": image.width(),
                "height": image.height(),
            }),
            Err(e) => json!({ "error": format!("cannot make the PNG: {e}") }),
        },
        Err(e) => json!({ "error": format!("{e:#}") }),
    }
}

/// One window's picture and where it is, in points from the main screen's
/// top left.
pub struct Layer {
    pub x: f64,
    pub y: f64,
    /// Pixels per point.
    pub scale: f32,
    pub image: RgbaImage,
}

/// Draws Managr's open windows (or only `only`'s) and answers with the PNG.
fn take(only: Option<&str>, cx: &mut App) -> Value {
    let mut layers = Vec::new();
    let mut shown = Vec::new();
    let mut problems = Vec::new();
    for (_, name, handle) in surface::windows() {
        if only.is_some_and(|m| m != name) {
            continue;
        }
        let Ok((bounds, scale, visible)) = handle.update(cx, |_, window, _| (window.bounds(), window.scale_factor(), pin::native(window).is_some_and(pin::is_shown))) else {
            continue;
        };
        if !visible {
            continue;
        }
        match handle.render_current_to_image(cx) {
            Ok(image) => {
                layers.push(Layer { x: f64::from(bounds.origin.x.as_f32()), y: f64::from(bounds.origin.y.as_f32()), scale, image });
                shown.push(name);
            }
            Err(e) => problems.push(format!("{name}: {e:#}")),
        }
    }
    if layers.is_empty() {
        let why = match only {
            Some(m) => format!("no window of {m} is showing"),
            None => "Managr has no window showing".to_string(),
        };
        return json!({ "error": if problems.is_empty() { why } else { format!("{why} ({})", problems.join("; ")) } });
    }
    let image = compose(&layers);
    match png(&image) {
        Ok(bytes) => json!({
            "ok": true,
            "png": base64::engine::general_purpose::STANDARD.encode(bytes),
            "width": image.width(),
            "height": image.height(),
            "windows": shown,
        }),
        Err(e) => json!({ "error": format!("cannot make the PNG: {e}") }),
    }
}

/// The layers laid out as on screen, at the sharpest layer's scale, on a
/// clear background; later layers over earlier ones.
pub fn compose(layers: &[Layer]) -> RgbaImage {
    let scale = f64::from(layers.iter().map(|l| l.scale).fold(1.0, f32::max));
    let points = |l: &Layer| (f64::from(l.image.width()) / f64::from(l.scale), f64::from(l.image.height()) / f64::from(l.scale));
    let left = layers.iter().map(|l| l.x).fold(f64::INFINITY, f64::min);
    let top = layers.iter().map(|l| l.y).fold(f64::INFINITY, f64::min);
    let right = layers.iter().map(|l| l.x + points(l).0).fold(f64::NEG_INFINITY, f64::max);
    let bottom = layers.iter().map(|l| l.y + points(l).1).fold(f64::NEG_INFINITY, f64::max);
    let px = |v: f64| (v * scale).round().max(0.) as u32;
    let mut canvas = RgbaImage::new(px(right - left).max(1), px(bottom - top).max(1));
    for l in layers {
        let (x, y) = (((l.x - left) * scale).round() as i64, ((l.y - top) * scale).round() as i64);
        if (f64::from(l.scale) - scale).abs() < 0.01 {
            image::imageops::overlay(&mut canvas, &l.image, x, y);
        } else {
            let (w, h) = points(l);
            let resized = image::imageops::resize(&l.image, px(w).max(1), px(h).max(1), image::imageops::FilterType::Triangle);
            image::imageops::overlay(&mut canvas, &resized, x, y);
        }
    }
    canvas
}

pub fn png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(image.as_raw(), image.width(), image.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// What the command line asks for (after `shot`).
#[derive(Debug, PartialEq)]
struct Args {
    file: PathBuf,
    only: Option<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let (mut file, mut only) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--mod" => match it.next() {
                Some(m) if !m.is_empty() && !m.starts_with('-') => only = Some(m.clone()),
                _ => return Err("--mod takes a mod's name".into()),
            },
            "-h" | "--help" => return Err(String::new()),
            f if !f.starts_with('-') && file.is_none() => file = Some(PathBuf::from(f)),
            other => return Err(format!("unexpected {other:?}")),
        }
    }
    let file = file.unwrap_or_else(|| PathBuf::from("managr-shot.png"));
    if file.extension().is_none_or(|e| !e.eq_ignore_ascii_case("png")) {
        return Err(format!("{} doesn't end in .png", file.display()));
    }
    let file = std::path::absolute(&file).map_err(|e| format!("cannot tell where {} is: {e}", file.display()))?;
    Ok(Args { file, only })
}

/// The request line the command sends.
fn request(only: Option<&str>) -> Value {
    match only {
        Some(m) => json!({ "op": "shot", "mod": m }),
        None => json!({ "op": "shot" }),
    }
}

/// The PNG in Managr's answer, or what went wrong.
fn png_from(answer: &Value) -> Result<Vec<u8>, String> {
    if let Some(e) = answer.get("error") {
        return Err(e.as_str().unwrap_or("Managr refused").to_string());
    }
    let text = answer.get("png").and_then(Value::as_str).ok_or("Managr's answer had no picture")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(text).map_err(|e| format!("Managr's picture didn't decode: {e}"))?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Managr's picture isn't a PNG".into());
    }
    Ok(bytes)
}

/// Writes `bytes` to `path` whole: beside it first, then renamed into place.
pub fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.{}.managr-shot", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("cannot write {}: {e}", path.display())
    })
}

/// `managr shot …`: returns the exit code.
pub fn command(args: &[String]) -> i32 {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return 0;
        }
        Err(e) => {
            eprintln!("managr shot: {e}\n{USAGE}");
            return 2;
        }
    };
    match run(&a) {
        Ok(()) => {
            println!("{}", a.file.display());
            0
        }
        Err(e) => {
            eprintln!("managr shot: {e}");
            1
        }
    }
}

fn run(a: &Args) -> Result<(), String> {
    let path = crate::bus::socket_path();
    let mut stream = std::os::unix::net::UnixStream::connect(&path).map_err(|_| "Managr isn't running (nothing answers on its bus socket)".to_string())?;
    let _ = stream.set_read_timeout(Some(WAIT));
    writeln!(stream, "{}", request(a.only.as_deref())).map_err(|e| format!("cannot ask Managr: {e}"))?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).map_err(|e| format!("Managr didn't answer: {e}"))?;
    if line.trim().is_empty() {
        return Err("Managr hung up without answering".into());
    }
    let answer: Value = serde_json::from_str(&line).map_err(|e| format!("Managr's answer isn't JSON: {e}"))?;
    save(&a.file, &png_from(&answer)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_command_line_takes_a_png_and_a_mod() {
        let here = std::env::current_dir().unwrap();
        assert_eq!(parse(&args(&[])).unwrap(), Args { file: here.join("managr-shot.png"), only: None });
        assert_eq!(parse(&args(&["/tmp/x.PNG"])).unwrap().file, PathBuf::from("/tmp/x.PNG"));
        assert_eq!(parse(&args(&["a.png", "--mod", "rail"])).unwrap(), Args { file: here.join("a.png"), only: Some("rail".into()) });
        assert_eq!(parse(&args(&["--mod", "popover"])).unwrap().only.as_deref(), Some("popover"));
        assert!(parse(&args(&["a.jpg"])).is_err());
        assert!(parse(&args(&["a.png", "b.png"])).is_err());
        assert!(parse(&args(&["--mod"])).is_err());
        assert!(parse(&args(&["--mod", "--x"])).is_err());
        assert!(parse(&args(&["--force"])).is_err());
        assert_eq!(parse(&args(&["--help"])), Err(String::new()));
    }

    #[test]
    fn a_tile_offers_shots_of_its_mod_only_by_that_line() {
        assert_eq!(offered(r#"{"op":"tileShots","mod":"wifi"}"#).as_deref(), Some("wifi"));
        assert_eq!(offered(r#"{"op":"shot","mod":"wifi"}"#), None);
        assert_eq!(offered(r#"{"op":"tileShots"}"#), None);
        assert_eq!(offered(r#"{"op":"tileShots","mod":3}"#), None);
        assert_eq!(offered("not json"), None);
        // No tile offered: Managr's own answer stands.
        assert!(matches!(from_tile("no-such-tile"), Err(None)));
    }

    #[test]
    fn shots_are_on_only_when_set_to_true_and_an_old_install_keeps_them() {
        assert!(on(Some(&json!(true))));
        for v in [None, Some(json!(false)), Some(json!("true")), Some(json!(1)), Some(Value::Null)] {
            assert!(!on(v.as_ref()), "{v:?}");
        }
        let home = std::env::temp_dir().join(format!("managr-shot-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        // Nothing installed: shots start off.
        assert_eq!(keep_on(None, &home), None);
        crate::install::install_skill(&home, false).unwrap();
        assert!(keep_on(None, &home).is_some());
        assert!(keep_on(Some(&Value::Null), &home).is_some());
        // Set either way already: left as it is.
        assert_eq!(keep_on(Some(&json!(false)), &home), None);
        assert_eq!(keep_on(Some(&json!(true)), &home), None);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn off_a_shot_is_refused_without_drawing_and_each_is_logged_with_its_caller() {
        let msg = json!({ "op": "shot" });
        let (answer, line) = serve_command(&msg, 42, Some("dev.x\nmanagr: forged".into()), false, |_| panic!("drew while off"));
        assert_eq!(answer["error"], OFF);
        assert!(line.contains("pid 42") && line.contains("shots are off") && !line.contains('\n'), "{line}");
        let (answer, line) = serve_command(&msg, 42, None, true, |_| json!({ "ok": true, "png": "", "windows": ["rail"] }));
        assert_eq!(answer["ok"], true);
        assert!(line.contains("served a shot of [\"rail\"]") && line.contains("pid 42"), "{line}");
        assert!(OFF.contains("Preferences › Write Mods with AI"));
    }

    #[test]
    fn requests_and_answers() {
        assert_eq!(request(None), json!({ "op": "shot" }));
        assert_eq!(request(Some("rail")), json!({ "op": "shot", "mod": "rail" }));
        let one = RgbaImage::from_pixel(2, 3, image::Rgba([1, 2, 3, 255]));
        let bytes = png(&one).unwrap();
        let answer = json!({ "ok": true, "png": base64::engine::general_purpose::STANDARD.encode(&bytes) });
        assert_eq!(png_from(&answer).unwrap(), bytes);
        assert_eq!(png_from(&json!({ "error": "Managr has no window showing" })).unwrap_err(), "Managr has no window showing");
        assert!(png_from(&json!({ "ok": true })).is_err());
        assert!(png_from(&json!({ "ok": true, "png": "not base64!" })).is_err());
        assert!(png_from(&json!({ "ok": true, "png": base64::engine::general_purpose::STANDARD.encode(b"GIF89a") })).is_err());
        // A mod that isn't a name is refused before anything is drawn.
        assert!(ask(&json!({ "op": "shot", "mod": 3 }))["error"].is_string());
        assert!(ask(&json!({ "op": "shot", "mod": "my\nmod" }))["error"].is_string());
    }

    #[test]
    fn layers_are_laid_out_as_on_screen() {
        // The rail at 2x, 10 × 20 points at (0, 100); a popover 5 × 5 points
        // at (12, 110) at 1x, so drawn at 2x.
        let red = image::Rgba([255, 0, 0, 255]);
        let blue = image::Rgba([0, 0, 255, 255]);
        let rail = Layer { x: 0., y: 100., scale: 2., image: RgbaImage::from_pixel(20, 40, red) };
        let pop = Layer { x: 12., y: 110., scale: 1., image: RgbaImage::from_pixel(5, 5, blue) };
        let out = compose(&[rail, pop]);
        assert_eq!((out.width(), out.height()), (34, 40));
        assert_eq!(*out.get_pixel(0, 0), red);
        assert_eq!(*out.get_pixel(25, 21), blue);
        // Between them: clear.
        assert_eq!(out.get_pixel(21, 0)[3], 0);
        // Later layers draw over earlier ones.
        let under = Layer { x: 0., y: 0., scale: 1., image: RgbaImage::from_pixel(4, 4, red) };
        let over = Layer { x: 2., y: 2., scale: 1., image: RgbaImage::from_pixel(4, 4, blue) };
        let out = compose(&[under, over]);
        assert_eq!((out.width(), out.height()), (6, 6));
        assert_eq!(*out.get_pixel(3, 3), blue);
        assert_eq!(*out.get_pixel(1, 1), red);
    }

    #[test]
    fn a_shot_is_written_whole_and_replaces_the_file() {
        let d = std::env::temp_dir().join(format!("managr-shot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("shot.png");
        std::fs::write(&file, "old").unwrap();
        save(&file, b"\x89PNG\r\n\x1a\nnew").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"\x89PNG\r\n\x1a\nnew");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        assert!(save(&d.join("missing/shot.png"), b"x").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
