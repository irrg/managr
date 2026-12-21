//! Describer mods: tiny mods that turn an app's menu bar item into a better
//! short line. A describer's mod.json lists the items it knows
//! (`"describes": ["com.microsoft.OneDrive-mac"]`, bundle ids; `*` only after
//! a vendor's own prefix, never Apple's) and its `describe.js` exports
//! `describe(item)`, answering `{ name?, state?, icon? }` or null.
//!
//! Each describer runs in a QuickJS runtime of its own, on a thread of its
//! own, not in the mods' runtime: no `managr` module, no imports, no files,
//! its own memory and stack limits, a time limit per call. So it needs no
//! capabilities, and a slow or broken one can't hold up the menu bar mod
//! that asks (`describeItems()`): the caller waits at most `WAIT` for all
//! answers. QuickJS's interrupt only fires between JS steps, and a built-in
//! can loop in C for minutes, so a describer that misses its time is given
//! up on: switched off until its files change, its thread left behind (it
//! can't be stopped, only abandoned). A describer whose abandoned thread
//! still runs stays off, so each leaves at most one behind.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use quickjs::{CatchResultExt, Context, Function, Module, Runtime};

use super::*;

/// How long loading a describer may take (its top-level code).
const LOAD_LIMIT: Duration = Duration::from_millis(200);
/// How long one describe(item) may take.
const CALL_LIMIT: Duration = Duration::from_millis(20);
/// How long describeItems() waits for every describer's answers together.
const WAIT: Duration = Duration::from_millis(50);
/// Of that, how long it waits for describers still loading (they answer
/// null until they have), so a slow one can't eat the others' time.
const LOAD_WAIT: Duration = Duration::from_millis(10);
/// Slack between when the calls must end and when the caller stops
/// waiting: a describer that runs on time is never taken for a stuck one.
const GRACE: Duration = Duration::from_millis(5);
/// The largest describe.js Managr reads.
const MAX_SOURCE: u64 = 256 << 10;
/// Threads let go of while stuck, across all describers: past this, no new
/// describer starts until Managr restarts (renaming a stuck one can't leave more).
const MAX_LEFT: usize = 4;
/// Each describer's memory.
const MEMORY: usize = 8 << 20;
/// Each describer's JS stack, on a thread with room to spare.
const JS_STACK: usize = 256 << 10;
const THREAD_STACK: usize = 2 << 20;

/// Whether a `describes` entry is too broad to take: a bare `*`, a glob
/// without a vendor's own prefix (`com.example.*` is fine, `com.*` and
/// `*.OneDrive` aren't), or any glob over Apple's `com.apple.` ids.
/// Describers name bundle ids.
pub(super) fn too_broad(pattern: &str) -> bool {
    let Some(star) = pattern.find('*') else { return false };
    let prefix = pattern[..star].to_lowercase();
    let labels: Vec<&str> = prefix.split('.').collect();
    // At least two whole labels before the star: "vendor.domain." and on.
    let whole = labels.len() >= 3 && labels[..labels.len() - 1].iter().all(|l| !l.is_empty());
    !whole || prefix.starts_with("com.apple.") || prefix == "com.apple"
}

fn describes_list(m: &serde_json::Value) -> Vec<String> {
    let list = m.get("describes").and_then(|d| d.as_array()).cloned().unwrap_or_default();
    list.iter().filter_map(|d| d.as_str()).map(str::trim).filter(|d| !d.is_empty()).map(String::from).collect()
}

/// The bundle ids (or patterns) a mod describes, from its mod.json, less
/// the ones too broad to take.
pub(super) fn describes_of(m: &serde_json::Value) -> Vec<String> {
    describes_list(m).into_iter().filter(|d| !too_broad(d)).collect()
}

/// What a mod describes (empty for any other mod).
pub fn describes(name: &str) -> Vec<String> {
    describes_of(&manifest(name))
}

/// Whether a describer's list names an item's bundle id.
pub(super) fn names_item(describes: &[String], bundle: &str) -> bool {
    !bundle.is_empty() && describes.iter().any(|p| !too_broad(p) && glob(p, bundle))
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

/// Why a call gave no answer.
#[derive(Debug, PartialEq)]
enum Fail {
    /// Ran past its time, whether or not it then returned: off.
    Late,
    /// Threw, or answered something that isn't JSON: just this answer.
    Threw(String),
    /// Not asked: too little of the caller's wait was left.
    NoTime,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fail::Late => write!(f, "took too long"),
            Fail::Threw(e) => write!(f, "{e}"),
            Fail::NoTime => write!(f, "not asked in time"),
        }
    }
}

fn threw(e: impl std::fmt::Display) -> Fail {
    Fail::Threw(e.to_string())
}

/// One describer's QuickJS runtime, with `describe` loaded. Lives on its
/// worker thread.
struct Sandbox {
    deadline: Arc<Mutex<Option<Instant>>>,
    // Before the runtime: a context goes first.
    ctx: Context,
    rt: Runtime,
}

impl Sandbox {
    fn new(name: &str, source: String) -> Result<Sandbox, Fail> {
        if let Some(why) = refusal(&source) {
            return Err(Fail::Threw(why));
        }
        let rt = Runtime::new().map_err(threw)?;
        rt.set_memory_limit(MEMORY);
        rt.set_max_stack_size(JS_STACK);
        let deadline: Arc<Mutex<Option<Instant>>> = Arc::default();
        let d = deadline.clone();
        // Stops JS that runs past its time (between steps; not inside a built-in).
        rt.set_interrupt_handler(Some(Box::new(move || d.lock().unwrap().is_some_and(|t| Instant::now() > t))));
        let ctx = Context::full(&rt).map_err(threw)?;
        let sandbox = Sandbox { deadline, ctx, rt };
        sandbox.timed(Instant::now() + LOAD_LIMIT, || {
            sandbox.ctx.with(|ctx| {
                let module = Module::declare(ctx.clone(), format!("{name}/describe.js"), source).catch(&ctx).map_err(threw)?;
                let (module, done) = module.eval().catch(&ctx).map_err(threw)?;
                done.finish::<()>().catch(&ctx).map_err(threw)?;
                let f: Function = module.get("describe").map_err(|_| threw("describe.js doesn't export a describe function"))?;
                ctx.globals().set("__describe", f).map_err(threw)
            })
        })?;
        Ok(sandbox)
    }

    /// Runs `f`, then whatever jobs it left (promises, finalizers), all by
    /// `until`. Past it is late, whether or not `f` returned.
    fn timed<T>(&self, until: Instant, f: impl FnOnce() -> Result<T, Fail>) -> Result<T, Fail> {
        *self.deadline.lock().unwrap() = Some(until);
        let out = f();
        while self.rt.is_job_pending() && Instant::now() <= until {
            let _ = self.rt.execute_pending_job();
        }
        let left = self.rt.is_job_pending();
        *self.deadline.lock().unwrap() = None;
        if left || Instant::now() > until { Err(Fail::Late) } else { out }
    }

    /// One item: its cleaned answer, or why not. Due by `until` at the latest.
    fn call(&self, item: &serde_json::Value, until: Instant) -> Result<serde_json::Value, Fail> {
        let json = item.to_string();
        let until = until.min(Instant::now() + CALL_LIMIT);
        let text = self.timed(until, || {
            self.ctx.with(|ctx| {
                let f: Function = ctx.globals().get("__describe").map_err(threw)?;
                let arg = ctx.json_parse(json).catch(&ctx).map_err(threw)?;
                let out: quickjs::Value = f.call((arg,)).catch(&ctx).map_err(threw)?;
                if out.is_null() || out.is_undefined() {
                    return Ok(None);
                }
                let s = ctx.json_stringify(out).catch(&ctx).map_err(threw)?;
                s.map(|s| s.to_string().map_err(threw)).transpose()
            })
        })?;
        let v = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Ok(clean(&v, crate::assets::has_icon))
    }
}

/// From a describer's thread: loaded (or why not), then answers.
enum Reply {
    Loaded(Result<(), Fail>),
    Answers(Vec<Result<serde_json::Value, Fail>>),
}

/// Items for a describer, each due by the instant.
type Job = (Vec<serde_json::Value>, Instant);

/// Marks a thread finished, however it ends.
struct Alive(Arc<AtomicBool>);

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// A describer's thread, as Managr sees it.
struct Worker {
    jobs: Sender<Job>,
    replies: Receiver<Reply>,
    alive: Arc<AtomicBool>,
    started: Instant,
    ready: bool,
}

impl Worker {
    fn spawn(name: &str, file: PathBuf) -> std::io::Result<Worker> {
        let (jobs, jobs_rx) = mpsc::channel::<Job>();
        let (replies_tx, replies) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        let mark = Alive(alive.clone());
        let label = name.to_string();
        std::thread::Builder::new().name(format!("describer {name}")).stack_size(THREAD_STACK).spawn(move || {
            let _mark = mark;
            let source = std::fs::read_to_string(&file).map_err(|e| Fail::Threw(format!("can't read describe.js: {e}")));
            let sandbox = match source.and_then(|source| Sandbox::new(&label, source)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = replies_tx.send(Reply::Loaded(Err(e)));
                    return;
                }
            };
            if replies_tx.send(Reply::Loaded(Ok(()))).is_err() {
                return;
            }
            // Until Managr lets go of it.
            while let Ok((items, until)) = jobs_rx.recv() {
                let mut answers = Vec::with_capacity(items.len());
                for item in &items {
                    // Too little time left for a whole call: no answer this time, no blame.
                    if until.saturating_duration_since(Instant::now()) < CALL_LIMIT {
                        answers.push(Err(Fail::NoTime));
                        continue;
                    }
                    let a = sandbox.call(item, until);
                    let late = a == Err(Fail::Late);
                    answers.push(a);
                    if late {
                        break;
                    }
                }
                if replies_tx.send(Reply::Answers(answers)).is_err() {
                    return;
                }
            }
        })?;
        Ok(Worker { jobs, replies, alive, started: Instant::now(), ready: false })
    }
}

/// What a describer's files looked like when loaded: reloaded on a change.
type Stamp = (Option<SystemTime>, Option<SystemTime>);

fn stamp(dir: &std::path::Path) -> Stamp {
    let modified = |f: &str| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok();
    (modified("mod.json"), modified("describe.js"))
}

struct Describer {
    dir: PathBuf,
    stamp: Stamp,
    describes: Vec<String>,
    /// Its thread, while it's on.
    worker: Option<Worker>,
    /// Off until its files change: it failed to load or ran late.
    off: bool,
    /// The last thread let go of, which may still be running (stuck in a
    /// built-in): no new one until it ends.
    left: Option<Arc<AtomicBool>>,
}

impl Describer {
    /// Lets go of its thread: it ends when idle, or whenever a stuck call does.
    fn release(&mut self) -> Option<Arc<AtomicBool>> {
        let w = self.worker.take()?;
        self.left = Some(w.alive.clone());
        Some(w.alive)
    }

    fn switch_off(&mut self) -> Option<Arc<AtomicBool>> {
        self.off = true;
        self.release()
    }
}

/// A describer to ask: its name, folder and what it describes.
struct Entry {
    name: String,
    dir: PathBuf,
    describes: Vec<String>,
    /// Patterns too broad to take, logged.
    refused: Vec<String>,
}

#[derive(Default)]
struct Engine {
    describers: HashMap<String, Describer>,
    /// Every thread let go of that may still run, whoever's it was.
    left: Vec<Arc<AtomicBool>>,
    /// Problems already logged, so a broken describer logs once.
    logged: HashSet<String>,
}

impl Engine {
    fn log(&mut self, name: &str, problem: &str) {
        if self.logged.insert(format!("{name}: {problem}")) {
            eprintln!("managr: describer {name}: {problem}");
        }
    }

    /// Starts (or restarts) a describer's thread when it's new, its files
    /// changed, or it was let go of while not asked.
    fn load(&mut self, e: &Entry) {
        let stamp = stamp(&e.dir);
        let changed = self.describers.get(&e.name).is_none_or(|d| d.stamp != stamp || d.dir != e.dir);
        if changed {
            self.logged.retain(|l| !l.starts_with(&format!("{}: ", e.name)));
            let left = self.describers.remove(&e.name).and_then(|mut d| {
                self.left.extend(d.release());
                d.left
            });
            if !e.refused.is_empty() {
                self.log(&e.name, &format!("describes {} too broadly, so not those: name bundle ids (a `*` only after your own prefix, never com.apple.)", e.refused.join(", ")));
            }
            // Nothing left to describe: nothing to run.
            let off = e.describes.is_empty();
            self.describers.insert(e.name.clone(), Describer { dir: e.dir.clone(), stamp, describes: e.describes.clone(), worker: None, off, left });
        }
        let d = self.describers.get_mut(&e.name).unwrap();
        if d.off || d.worker.is_some() {
            return;
        }
        if d.left.as_ref().is_some_and(|a| a.load(Ordering::SeqCst)) {
            d.off = true;
            self.log(&e.name, "its last call is still running, so it stays off until Managr restarts");
            return;
        }
        d.left = None;
        self.left.retain(|a| a.load(Ordering::SeqCst));
        let file = e.dir.join("describe.js");
        let started = if self.left.len() >= MAX_LEFT {
            Err("not started: too many describers are stuck; on again after Managr restarts".to_string())
        } else {
            match std::fs::metadata(&file) {
                Err(err) => Err(format!("can't read describe.js: {err}")),
                Ok(m) if m.len() > MAX_SOURCE => Err(format!("describe.js is over {} KB", MAX_SOURCE >> 10)),
                Ok(_) => Worker::spawn(&e.name, file).map_err(|err| format!("can't start: {err}")),
            }
        };
        let d = self.describers.get_mut(&e.name).unwrap();
        match started {
            Ok(w) => d.worker = Some(w),
            Err(why) => {
                d.off = true;
                self.log(&e.name, &why);
            }
        }
    }

    /// Hears from a loading describer, waiting until `until` at most.
    fn hear_loaded(&mut self, name: &str, until: Instant) {
        let d = self.describers.get_mut(name).unwrap();
        let Some(w) = d.worker.as_mut().filter(|w| !w.ready) else { return };
        // Past its time to load, it isn't waited on again.
        let past = w.started.elapsed() > LOAD_LIMIT + WAIT;
        let wait = if past { Duration::ZERO } else { until.saturating_duration_since(Instant::now()) };
        let problem = match w.replies.recv_timeout(wait) {
            Ok(Reply::Loaded(Ok(()))) => {
                w.ready = true;
                return;
            }
            Ok(Reply::Loaded(Err(Fail::Late))) => format!("took longer than {} ms to load", LOAD_LIMIT.as_millis()),
            Ok(Reply::Loaded(Err(e))) => e.to_string(),
            Ok(Reply::Answers(_)) => "answered before it loaded".into(),
            Err(RecvTimeoutError::Timeout) if w.started.elapsed() <= LOAD_LIMIT + WAIT => return,
            Err(RecvTimeoutError::Timeout) => format!("didn't load within {} ms, so it was given up on", LOAD_LIMIT.as_millis()),
            Err(RecvTimeoutError::Disconnected) => "stopped while loading".into(),
        };
        let left = d.switch_off();
        self.left.extend(left);
        self.log(name, &problem);
    }

    fn describe(&mut self, order: &[Entry], items: &[serde_json::Value]) -> Vec<serde_json::Value> {
        let start = Instant::now();
        // The caller waits until `until`; calls must end by `due`.
        let until = start + WAIT;
        let due = until - GRACE;
        // Describers no longer asked let go of their threads (keeping the
        // note of one that may still run).
        for (name, d) in self.describers.iter_mut() {
            if !order.iter().any(|e| &e.name == name) {
                self.left.extend(d.release());
            }
        }
        for e in order {
            self.load(e);
        }
        // Most load in a millisecond: heard from within the wait, they answer now.
        for e in order {
            self.hear_loaded(&e.name, start + LOAD_WAIT);
        }
        // Each item to the first describer that names it and is on; null
        // while it loads.
        let mut out = vec![serde_json::Value::Null; items.len()];
        let mut asked: Vec<(&str, Vec<usize>)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let bundle = item.get("bundle").and_then(|b| b.as_str()).unwrap_or_default();
            let Some(e) = order.iter().find(|e| self.describers.get(&e.name).is_some_and(|d| d.worker.is_some() && names_item(&d.describes, bundle))) else { continue };
            if !self.describers[&e.name].worker.as_ref().unwrap().ready {
                continue;
            }
            match asked.iter_mut().find(|(n, _)| *n == e.name) {
                Some((_, list)) => list.push(i),
                None => asked.push((&e.name, vec![i])),
            }
        }
        // All at once, each on its own thread, then the answers by `until`.
        // Too little time left (the loads took it): none asked this time.
        if due.saturating_duration_since(Instant::now()) < CALL_LIMIT {
            return out;
        }
        let mut sent = Vec::new();
        for (name, list) in asked {
            let d = self.describers.get_mut(name).unwrap();
            let job = (list.iter().map(|&i| items[i].clone()).collect(), due);
            if d.worker.as_ref().unwrap().jobs.send(job).is_ok() {
                sent.push((name, list));
            } else {
                let left = d.switch_off();
                self.left.extend(left);
                self.log(name, "stopped");
            }
        }
        for (name, list) in sent {
            let d = self.describers.get_mut(name).unwrap();
            let w = d.worker.as_ref().unwrap();
            let problem = match w.replies.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Reply::Answers(answers)) => {
                    let mut problem = None;
                    for (i, a) in list.iter().zip(answers) {
                        match a {
                            Ok(v) => out[*i] = v,
                            Err(Fail::Late) => problem = Some(format!("took longer than {} ms, so it's off until it changes", CALL_LIMIT.as_millis())),
                            Err(Fail::NoTime) => {}
                            Err(e) => self.log(name, &e.to_string()),
                        }
                    }
                    problem
                }
                Ok(Reply::Loaded(_)) => Some("loaded twice".into()),
                Err(RecvTimeoutError::Timeout) => Some(format!("didn't answer within {} ms, so it was given up on until it changes", WAIT.as_millis())),
                Err(RecvTimeoutError::Disconnected) => Some("stopped".into()),
            };
            if let Some(problem) = problem {
                let left = self.describers.get_mut(name).unwrap().switch_off();
                self.left.extend(left);
                self.log(name, &problem);
            }
        }
        out
    }
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// What describer mods say about menu bar items: one answer per item, in
/// order, `{ name?, state?, icon? }` or null. Waits `WAIT` at most.
pub fn describe_items(items: &[serde_json::Value]) -> Vec<serde_json::Value> {
    // Describers in name order, the ones switched on: the first that names an item answers.
    let order: Vec<Entry> = names()
        .into_iter()
        .filter(|n| is_enabled(n))
        .filter_map(|name| {
            let all = describes_list(&manifest(&name));
            let dir = dir(&name);
            (!all.is_empty() && dir.join("describe.js").is_file()).then(|| {
                let (refused, describes) = all.into_iter().partition(|d| too_broad(d));
                Entry { name, dir, describes, refused }
            })
        })
        .collect();
    let mut engine = ENGINE.lock().unwrap_or_else(|p| p.into_inner());
    engine.get_or_insert_with(Engine::default).describe(&order, items)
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
    fn describers_name_bundle_ids() {
        for broad in ["*", "**", "*.OneDrive", "com.*", "com.appl*", "com.apple.*", "COM.Apple.menuextra.*", "com.apple*.x", ".*", "com..*", "*com.example.x"] {
            assert!(too_broad(broad), "{broad}");
        }
        for fine in ["com.example.*", "com.microsoft.OneDrive*", "com.apple.menuextra.wifi", "com.example.app"] {
            assert!(!too_broad(fine), "{fine}");
        }
        let m = serde_json::json!({ "describes": ["*", "com.apple.*", "com.example.app"] });
        assert_eq!(describes_of(&m), vec!["com.example.app".to_string()]);
        // Even handed straight to names_item, a broad pattern names nothing.
        assert!(!names_item(&["*".into()], "com.apple.menuextra.wifi"));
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

    // Runs a real describe.js source in a sandbox of its own, on this thread.
    fn run(source: &str, item: serde_json::Value) -> Result<serde_json::Value, Fail> {
        let sandbox = Sandbox::new("test", source.into())?;
        sandbox.call(&item, Instant::now() + CALL_LIMIT)
    }

    fn item() -> serde_json::Value {
        serde_json::json!({ "bundle": "com.microsoft.OneDrive-mac", "title": "OneDrive\nPaused" })
    }

    #[test]
    fn a_describer_runs_alone_and_on_time() {
        let ok = "export function describe(item) { return { name: item.title.split('\\n')[0], state: 'Paused', icon: 'pause' }; }";
        assert_eq!(run(ok, item()).unwrap(), serde_json::json!({ "name": "OneDrive", "state": "Paused", "icon": "pause" }));
        assert_eq!(run("export function describe() { return null; }", item()).unwrap(), serde_json::Value::Null);
        // A throw is an error, not a crash.
        assert!(matches!(run("export function describe() { throw new Error('no'); }", item()), Err(Fail::Threw(e)) if e.contains("no")));
        // A loop forever is stopped, and late.
        assert_eq!(run("export function describe() { for (;;) {} }", item()), Err(Fail::Late));
        // Top-level code is time-limited too.
        assert_eq!(run("for (;;) {}\nexport function describe() {}", item()).err(), Some(Fail::Late));
        // Work left behind as jobs runs within the call's time, and counts.
        assert_eq!(run("export function describe() { Promise.resolve().then(() => { for (;;) {} }); return null; }", item()), Err(Fail::Late));
        // No imports of any kind: managr is refused, anything else has no loader.
        assert!(run("import { quit } from 'managr';\nexport function describe() {}", item()).is_err());
        assert!(run("import { x } from './other.js';\nexport function describe() {}", item()).is_err());
        assert!(matches!(run("export function nothing() {}", item()), Err(Fail::Threw(e)) if e.contains("describe")));
        // Each has its own memory limit.
        // (Many allocations past the limit, each cheap to make: building big strings
        // instead takes most of CALL_LIMIT in a debug build and can turn up Late.)
        assert!(matches!(run("export function describe() { const a = []; for (let i = 0; i < 64; i++) a.push(new ArrayBuffer(1 << 20)); return null; }", item()), Err(Fail::Threw(e)) if e.contains("out of memory")));
        // And its own stack limit.
        assert!(matches!(run("function f(n) { return f(n + 1) + 1; }\nexport function describe() { f(0); }", item()), Err(Fail::Threw(_))));
    }

    #[test]
    fn a_late_answer_is_still_late() {
        // Returns, but only after its time: no answer.
        let slow = "export function describe() { const t = Date.now(); while (Date.now() - t < 30) {} return { name: 'x' }; }";
        let sandbox = Sandbox::new("test", slow.into()).unwrap();
        assert_eq!(sandbox.call(&item(), Instant::now() + Duration::from_secs(5)), Err(Fail::Late));
    }

    #[test]
    fn the_onedrive_describer_runs_in_quickjs() {
        let source = include_str!("../../../mods/onedrive-status/describe.js");
        let say = |title: &str| run(source, serde_json::json!({ "bundle": "com.microsoft.OneDrive-mac", "title": title })).unwrap();
        assert_eq!(say("OneDrive\nBacked up and synced"), serde_json::json!({ "name": "OneDrive", "state": "Synced" }));
        assert_eq!(say("OneDrive\nPaused"), serde_json::json!({ "name": "OneDrive", "state": "Paused", "icon": "pause" }));
        assert_eq!(say("OneDrive\nSign in"), serde_json::json!({ "name": "OneDrive", "state": "Needs attention", "icon": "triangle-alert" }));
    }

    fn folder(tag: &str, source: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("managr-describer-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("describe.js"), source).unwrap();
        dir
    }

    #[test]
    fn a_describer_stuck_in_a_builtin_never_holds_up_the_caller() {
        // Loops in C: the interrupt never fires. Its thread is left behind.
        let stuck = folder("stuck", "export function describe() { return Array.prototype.lastIndexOf.call({ length: 2 ** 40 }, 1); }");
        let fine = folder("fine", "export function describe(item) { return { name: item.app }; }");
        let order = vec![
            Entry { name: "a-stuck".into(), dir: stuck.clone(), describes: vec!["com.example.stuck".into()], refused: vec![] },
            Entry { name: "b-fine".into(), dir: fine.clone(), describes: vec!["com.example.fine".into()], refused: vec![] },
        ];
        let items = [serde_json::json!({ "bundle": "com.example.stuck", "app": "Stuck" }), serde_json::json!({ "bundle": "com.example.fine", "app": "Fine" })];
        let mut engine = Engine::default();
        for round in 0..3 {
            let t = Instant::now();
            let out = engine.describe(&order, &items);
            assert!(t.elapsed() < WAIT + Duration::from_millis(30), "round {round}: {:?}", t.elapsed());
            assert_eq!(out, vec![serde_json::Value::Null, serde_json::json!({ "name": "Fine" })], "round {round}");
        }
        let d = &engine.describers["a-stuck"];
        assert!(d.off && d.worker.is_none());
        let left = d.left.clone().unwrap();
        assert!(left.load(Ordering::SeqCst));
        // Saved again while its thread is still stuck: it stays off, no second thread.
        std::thread::sleep(Duration::from_millis(1100));
        std::fs::write(stuck.join("describe.js"), "export function describe() { return { name: 'again' }; }").unwrap();
        let out = engine.describe(&order, &items);
        assert_eq!(out[0], serde_json::Value::Null);
        let d = &engine.describers["a-stuck"];
        assert!(d.off && d.worker.is_none() && Arc::ptr_eq(d.left.as_ref().unwrap(), &left));
        let _ = std::fs::remove_dir_all(&stuck);
        let _ = std::fs::remove_dir_all(&fine);
    }

    #[test]
    fn a_describer_that_ran_late_comes_back_when_saved() {
        let dir = folder("late", "export function describe() { for (;;) {} }");
        let order = vec![Entry { name: "late".into(), dir: dir.clone(), describes: vec!["com.example.late".into()], refused: vec![] }];
        let items = [serde_json::json!({ "bundle": "com.example.late", "app": "Late" })];
        let mut engine = Engine::default();
        assert_eq!(engine.describe(&order, &items), vec![serde_json::Value::Null]);
        assert!(engine.describers["late"].off);
        // Its thread wasn't stuck (the interrupt stopped it), so it ends.
        let left = engine.describers["late"].left.clone().unwrap();
        let t = Instant::now();
        while left.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!left.load(Ordering::SeqCst));
        std::thread::sleep(Duration::from_millis(1100));
        std::fs::write(dir.join("describe.js"), "export function describe(item) { return { name: item.app }; }").unwrap();
        assert_eq!(engine.describe(&order, &items), vec![serde_json::json!({ "name": "Late" })]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_slow_loader_never_costs_another_describer_its_place() {
        // Legitimate but slow top-level code (under LOAD_LIMIT), first in order.
        let slow = folder("slowload", "const t = Date.now(); while (Date.now() - t < 60) {}\nexport function describe() { return { name: 'slow' }; }");
        let fine = folder("fine2", "export function describe(item) { return { name: item.app }; }");
        let order = vec![
            Entry { name: "a-slowload".into(), dir: slow.clone(), describes: vec!["com.example.slow".into()], refused: vec![] },
            Entry { name: "b-fine".into(), dir: fine.clone(), describes: vec!["com.example.fine".into()], refused: vec![] },
        ];
        let items = [serde_json::json!({ "bundle": "com.example.slow" }), serde_json::json!({ "bundle": "com.example.fine", "app": "Fine" })];
        let mut engine = Engine::default();
        for _ in 0..5 {
            let t = Instant::now();
            engine.describe(&order, &items);
            assert!(t.elapsed() < WAIT + Duration::from_millis(30), "{:?}", t.elapsed());
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(!engine.describers["b-fine"].off && !engine.describers["a-slowload"].off);
        assert_eq!(engine.describe(&order, &items), vec![serde_json::json!({ "name": "slow" }), serde_json::json!({ "name": "Fine" })]);
        let _ = std::fs::remove_dir_all(&slow);
        let _ = std::fs::remove_dir_all(&fine);
    }

    #[test]
    fn stuck_threads_are_capped_across_names() {
        let stuck = folder("stuck-many", "export function describe() { return [].includes.call({ length: 2 ** 40 }, 1); }");
        let item = [serde_json::json!({ "bundle": "com.example.stuck" })];
        let mut engine = Engine::default();
        // The same describer under one name after another, as a rename would.
        for n in 0..MAX_LEFT + 3 {
            let order = vec![Entry { name: format!("stuck-{n}"), dir: stuck.clone(), describes: vec!["com.example.stuck".into()], refused: vec![] }];
            engine.describe(&order, &item);
            engine.describe(&order, &item);
        }
        engine.left.retain(|a| a.load(Ordering::SeqCst));
        assert_eq!(engine.left.len(), MAX_LEFT);
        let _ = std::fs::remove_dir_all(&stuck);
    }

    #[test]
    fn a_huge_describe_js_isnt_read() {
        let dir = folder("huge", &format!("// {}\nexport function describe() {{ return {{ name: 'x' }}; }}", "x".repeat(MAX_SOURCE as usize)));
        let order = vec![Entry { name: "huge".into(), dir: dir.clone(), describes: vec!["com.example.huge".into()], refused: vec![] }];
        let mut engine = Engine::default();
        assert_eq!(engine.describe(&order, &[serde_json::json!({ "bundle": "com.example.huge" })]), vec![serde_json::Value::Null]);
        assert!(engine.describers["huge"].off && engine.describers["huge"].worker.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
