//! Describer mods: tiny mods that turn an app's menu bar item into a better
//! short line. A describer's mod.json lists the items it knows
//! (`"describes": ["com.microsoft.OneDrive-mac"]`, bundle ids, `*` as in
//! routes) and its `describe.js` exports `describe(item)`, answering
//! `{ name?, state?, icon? }` or null.
//!
//! Each describer runs in a bare QuickJS context of its own, not in the
//! mods' runtime: no `managr` module, no imports, no files, a time limit
//! per call. So it needs no capabilities, and a slow or broken one can't
//! hold up the menu bar mod that asks (`describeItems()`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use quickjs::{CatchResultExt, Context, Function, Module, Runtime};

use super::*;

/// How long loading a describer may take (its top-level code).
const LOAD_LIMIT: Duration = Duration::from_millis(200);
/// How long one describe(item) may take.
const CALL_LIMIT: Duration = Duration::from_millis(20);
/// Memory for all describers together.
const MEMORY: usize = 32 << 20;

/// The bundle ids (or patterns) a mod describes, from its mod.json.
pub(super) fn describes_of(m: &serde_json::Value) -> Vec<String> {
    let list = m.get("describes").and_then(|d| d.as_array()).cloned().unwrap_or_default();
    list.iter().filter_map(|d| d.as_str()).map(str::trim).filter(|d| !d.is_empty()).map(String::from).collect()
}

/// What a mod describes (empty for any other mod).
pub fn describes(name: &str) -> Vec<String> {
    describes_of(&manifest(name))
}

/// Whether a describer's list names an item's bundle id.
pub(super) fn names_item(describes: &[String], bundle: &str) -> bool {
    !bundle.is_empty() && describes.iter().any(|p| glob(p, bundle))
}

/// Why a describe.js won't load before running it: it imports `managr`.
/// (Any other import fails too: there's no module loader.)
pub(super) fn refusal(source: &str) -> Option<String> {
    let re = regex::Regex::new(r#"\bimport\b[^;]*?["']managr["']|\bimport\s*\(\s*["']managr["']"#).unwrap();
    re.is_match(source).then(|| "describe.js may not import \"managr\": a describer is plain JS, item in, words out".into())
}

/// A describer's answer, kept to what the menu bar uses: a short name, a
/// state (empty clears the title's) and an icon Managr ships. Null when
/// nothing usable is left.
pub(super) fn clean(v: &serde_json::Value, has_icon: impl Fn(&str) -> bool) -> serde_json::Value {
    let Some(o) = v.as_object() else { return serde_json::Value::Null };
    let text = |k: &str| o.get(k).and_then(|x| x.as_str()).map(|s| s.trim().chars().take(60).collect::<String>());
    let mut out = serde_json::Map::new();
    if let Some(name) = text("name").filter(|s| !s.is_empty()) {
        out.insert("name".into(), name.into());
    }
    if let Some(state) = text("state") {
        out.insert("state".into(), state.into());
    }
    if let Some(icon) = text("icon").filter(|s| has_icon(s)) {
        out.insert("icon".into(), icon.into());
    }
    if out.is_empty() { serde_json::Value::Null } else { serde_json::Value::Object(out) }
}

/// What a describer's files looked like when loaded: reloaded on a change.
type Stamp = (PathBuf, Option<SystemTime>, Option<SystemTime>);

fn stamp(name: &str) -> Stamp {
    let d = dir(name);
    let modified = |f: &str| std::fs::metadata(d.join(f)).and_then(|m| m.modified()).ok();
    let (a, b) = (modified("mod.json"), modified("describe.js"));
    (d, a, b)
}

struct Describer {
    stamp: Stamp,
    describes: Vec<String>,
    /// Its own context, with `describe` loaded; None when it failed to load
    /// or ran too long (until its files change).
    ctx: Option<Context>,
}

struct Engine {
    describers: HashMap<String, Describer>,
    /// Problems already logged, so a broken describer logs once.
    logged: HashSet<String>,
    deadline: Arc<Mutex<Option<Instant>>>,
    // Last: contexts go before their runtime.
    rt: Runtime,
}

impl Engine {
    fn new() -> Result<Engine, String> {
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(MEMORY);
        let deadline: Arc<Mutex<Option<Instant>>> = Arc::default();
        let d = deadline.clone();
        // Stops a describer that runs past its time.
        rt.set_interrupt_handler(Some(Box::new(move || d.lock().unwrap().is_some_and(|t| Instant::now() > t))));
        Ok(Engine { describers: HashMap::new(), logged: HashSet::new(), deadline, rt })
    }

    fn log(&mut self, name: &str, problem: &str) {
        if self.logged.insert(format!("{name}: {problem}")) {
            eprintln!("managr: describer {name}: {problem}");
        }
    }

    /// Runs `f` with a deadline; says so when it ran out.
    fn timed<T>(&self, limit: Duration, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        *self.deadline.lock().unwrap() = Some(Instant::now() + limit);
        let out = f();
        let late = self.deadline.lock().unwrap().take().is_some_and(|t| Instant::now() > t);
        match out {
            Err(_) if late => Err(format!("took longer than {} ms", limit.as_millis())),
            out => out,
        }
    }

    /// Loads (or reloads) a describer from its folder.
    fn load(&mut self, name: &str, describes: Vec<String>) {
        let stamp = stamp(name);
        if self.describers.get(name).is_some_and(|d| d.stamp == stamp) {
            return;
        }
        self.logged.retain(|l| !l.starts_with(&format!("{name}: ")));
        let ctx = match self.compile(name, &stamp.0) {
            Ok(ctx) => Some(ctx),
            Err(e) => {
                self.log(name, &e);
                None
            }
        };
        self.describers.insert(name.to_string(), Describer { stamp, describes, ctx });
    }

    fn compile(&self, name: &str, dir: &std::path::Path) -> Result<Context, String> {
        let source = std::fs::read_to_string(dir.join("describe.js")).map_err(|e| format!("can't read describe.js: {e}"))?;
        if let Some(why) = refusal(&source) {
            return Err(why);
        }
        let ctx = Context::full(&self.rt).map_err(|e| e.to_string())?;
        self.timed(LOAD_LIMIT, || {
            ctx.with(|ctx| {
                let module = Module::declare(ctx.clone(), format!("{name}/describe.js"), source).catch(&ctx).map_err(|e| e.to_string())?;
                let (module, done) = module.eval().catch(&ctx).map_err(|e| e.to_string())?;
                done.finish::<()>().catch(&ctx).map_err(|e| e.to_string())?;
                let f: Function = module.get("describe").map_err(|_| "describe.js doesn't export a describe function".to_string())?;
                ctx.globals().set("__describe", f).map_err(|e| e.to_string())
            })
        })?;
        Ok(ctx)
    }

    /// One item through one describer: its cleaned answer, or why not.
    fn call(&self, ctx: &Context, item: &serde_json::Value) -> Result<serde_json::Value, String> {
        let json = item.to_string();
        let text = self.timed(CALL_LIMIT, || {
            ctx.with(|ctx| {
                let f: Function = ctx.globals().get("__describe").map_err(|e| e.to_string())?;
                let arg = ctx.json_parse(json).catch(&ctx).map_err(|e| e.to_string())?;
                let out: quickjs::Value = f.call((arg,)).catch(&ctx).map_err(|e| e.to_string())?;
                if out.is_null() || out.is_undefined() {
                    return Ok(None);
                }
                let s = ctx.json_stringify(out).catch(&ctx).map_err(|e| e.to_string())?;
                s.map(|s| s.to_string().map_err(|e| e.to_string())).transpose()
            })
        })?;
        let v = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Ok(clean(&v, crate::assets::has_icon))
    }

    fn describe(&mut self, items: &[serde_json::Value]) -> Vec<serde_json::Value> {
        // Describers in name order, the ones switched on: the first that names an item answers.
        let order: Vec<(String, Vec<String>)> = names()
            .into_iter()
            .filter(|n| is_enabled(n))
            .map(|n| {
                let d = describes(&n);
                (n, d)
            })
            .filter(|(n, d)| !d.is_empty() && dir(n).join("describe.js").is_file())
            .collect();
        for (name, describes) in &order {
            self.load(name, describes.clone());
        }
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let bundle = item.get("bundle").and_then(|b| b.as_str()).unwrap_or_default();
            let Some(name) = order.iter().map(|(n, _)| n).find(|n| self.describers.get(*n).is_some_and(|d| d.ctx.is_some() && names_item(&d.describes, bundle))) else {
                out.push(serde_json::Value::Null);
                continue;
            };
            let ctx = self.describers[name].ctx.clone().unwrap();
            match self.call(&ctx, item) {
                Ok(v) => out.push(v),
                Err(e) => {
                    // Too slow: off until its files change. A throw: just this answer.
                    if e.starts_with("took longer") {
                        self.describers.get_mut(name).unwrap().ctx = None;
                    }
                    self.log(name, &e);
                    out.push(serde_json::Value::Null);
                }
            }
        }
        out
    }
}

thread_local! {
    static ENGINE: std::cell::RefCell<Option<Engine>> = const { std::cell::RefCell::new(None) };
}

/// What describer mods say about menu bar items: one answer per item, in
/// order, `{ name?, state?, icon? }` or null.
pub fn describe_items(items: &[serde_json::Value]) -> Vec<serde_json::Value> {
    ENGINE.with_borrow_mut(|engine| {
        if engine.is_none() {
            match Engine::new() {
                Ok(e) => *engine = Some(e),
                Err(e) => {
                    eprintln!("managr: describers are off: {e}");
                    return vec![serde_json::Value::Null; items.len()];
                }
            }
        }
        engine.as_mut().unwrap().describe(items)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_reads_mod_json() {
        let m = serde_json::json!({ "describes": ["com.microsoft.OneDrive-mac", " ", 3, "com.example.*"] });
        assert_eq!(describes_of(&m), vec!["com.microsoft.OneDrive-mac".to_string(), "com.example.*".into()]);
        assert!(describes_of(&serde_json::json!({})).is_empty());
        let d = describes_of(&m);
        assert!(names_item(&d, "com.microsoft.OneDrive-mac"));
        assert!(names_item(&d, "com.example.Thing"));
        assert!(!names_item(&d, "com.apple.menuextra.wifi"));
        assert!(!names_item(&d, ""));
    }

    #[test]
    fn describers_may_not_import_managr() {
        assert!(refusal("import { appleScript } from \"managr\";\nexport function describe() {}").is_some());
        assert!(refusal("import * as m from 'managr'").is_some());
        assert!(refusal("const m = import(\"managr\")").is_some());
        assert!(refusal("// imports nothing\nexport function describe(item) { return { state: \"managr\" }; }").is_none());
    }

    #[test]
    fn answers_are_cleaned() {
        let icons = |i: &str| i == "pause";
        assert_eq!(clean(&serde_json::json!({ "name": " OneDrive ", "state": "Synced", "icon": "nope" }), icons), serde_json::json!({ "name": "OneDrive", "state": "Synced" }));
        assert_eq!(clean(&serde_json::json!({ "icon": "pause", "name": "" }), icons), serde_json::json!({ "icon": "pause" }));
        assert_eq!(clean(&serde_json::json!({ "name": 3 }), icons), serde_json::Value::Null);
        assert_eq!(clean(&serde_json::json!("Synced"), icons), serde_json::Value::Null);
        let long = "x".repeat(100);
        assert_eq!(clean(&serde_json::json!({ "state": long }), icons)["state"].as_str().unwrap().len(), 60);
    }

    // Runs real describe.js sources in the engine (no mods folder needed).
    fn run(source: &str, item: serde_json::Value) -> Result<serde_json::Value, String> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = std::env::temp_dir().join(format!("managr-describer-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("describe.js"), source).unwrap();
        let engine = Engine::new()?;
        let ctx = engine.compile("test", &tmp)?;
        let out = engine.call(&ctx, &item);
        let _ = std::fs::remove_dir_all(&tmp);
        out
    }

    #[test]
    fn a_describer_runs_alone_and_on_time() {
        let item = serde_json::json!({ "bundle": "com.microsoft.OneDrive-mac", "title": "OneDrive\nPaused" });
        let ok = "export function describe(item) { return { name: item.title.split('\\n')[0], state: 'Paused', icon: 'pause' }; }";
        assert_eq!(run(ok, item.clone()).unwrap(), serde_json::json!({ "name": "OneDrive", "state": "Paused", "icon": "pause" }));
        assert_eq!(run("export function describe() { return null; }", item.clone()).unwrap(), serde_json::Value::Null);
        // A throw is an error, not a crash.
        assert!(run("export function describe() { throw new Error('no'); }", item.clone()).unwrap_err().contains("no"));
        // A loop forever is stopped.
        let slow = run("export function describe() { for (;;) {} }", item.clone()).unwrap_err();
        assert!(slow.starts_with("took longer"), "{slow}");
        // Top-level code is time-limited too.
        assert!(run("for (;;) {}\nexport function describe() {}", item.clone()).unwrap_err().starts_with("took longer"));
        // No imports of any kind: managr is refused, anything else has no loader.
        assert!(run("import { quit } from 'managr';\nexport function describe() {}", item.clone()).is_err());
        assert!(run("import { x } from './other.js';\nexport function describe() {}", item.clone()).is_err());
        assert!(run("export function nothing() {}", item).unwrap_err().contains("describe"));
    }

    #[test]
    fn the_onedrive_describer_runs_in_quickjs() {
        let source = include_str!("../../../mods/onedrive-status/describe.js");
        let say = |title: &str| run(source, serde_json::json!({ "bundle": "com.microsoft.OneDrive-mac", "title": title })).unwrap();
        assert_eq!(say("OneDrive\nBacked up and synced"), serde_json::json!({ "name": "OneDrive", "state": "Synced" }));
        assert_eq!(say("OneDrive\nPaused"), serde_json::json!({ "name": "OneDrive", "state": "Paused", "icon": "pause" }));
        assert_eq!(say("OneDrive\nSign in"), serde_json::json!({ "name": "OneDrive", "state": "Needs attention", "icon": "triangle-alert" }));
    }
}
