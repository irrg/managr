//! Managr's own window reader (0028), on `rift-sys`, Rift's Accessibility
//! layer split into a crate of its own: each regular app's standard windows
//! (title, frame, window server id, minimized), kept live through AX
//! observers on a thread of its own, for mods (`windows()`); and bringing
//! one forward (`raiseWindow`). Nothing of Rift's engine is involved.
//!
//! What it handles as Rift's layer does: Electron and Chromium apps keep
//! their accessibility tree off until asked (`AXManualAccessibility`), so
//! it asks, and reads them again a moment later; apps still launching are
//! watched until they finish, and apps that don't answer yet are retried,
//! less and less often; `AXWindows` can list a transient alias (a sheet or
//! dialog sharing a window's id) before the window itself, so one entry per
//! id is kept, the standard one. Windows the window server has ordered out
//! (closed Electron windows can linger in `AXWindows`) are left out, unless
//! minimized or their app is hidden.
//!
//! `AXWindows` lists only the current macOS Space's windows, so windows on
//! other macOS Spaces aren't listed (Rift's virtual workspaces, a spaces
//! provider's, are one macOS Space, so theirs are).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::{CFAbsoluteTimeGetCurrent, CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes};
use rift_sys::app::{ApplicationObservation, LaunchProperty, NSRunningApplicationExt, pid_t};
use rift_sys::axuielement::AXUIElement;
use rift_sys::observer::Observer;
use rift_sys::window_server::WindowServerId;

/// How often the reader looks at what its observers noted.
const TICK: Duration = Duration::from_millis(100);
/// Ticks between looks at which apps run (a second).
const APPS_EVERY: u32 = 10;
/// How long one AX call may wait on an app before giving up (seconds).
const AX_TIMEOUT: f32 = 1.0;
/// When an app is read again after it's first read: Electron apps build
/// their tree only once asked, and apps just launched open windows late.
const RECHECKS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

/// A window as mods see it (`windows()`), plus whether it's its app's main
/// window (focused, when that app is in front).
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// Its window server id (`window_server_id` in Rift's answers).
    pub id: u32,
    pub pid: i32,
    pub bundle: String,
    /// Its app's name.
    pub app: String,
    pub title: String,
    pub frame: Rect,
    pub minimized: bool,
    pub main: bool,
}

/// In points from the main screen's top left, as `screens()`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The latest windows read, apps in launch order, each app's windows as it
/// lists them (front to back, for most apps). Empty until the first read,
/// and in processes that don't read (tiles).
static LATEST: Mutex<Option<Arc<Vec<Window>>>> = Mutex::new(None);

pub fn latest() -> Arc<Vec<Window>> {
    LATEST.lock().unwrap().clone().unwrap_or_default()
}

fn publish(list: Vec<Window>) {
    *LATEST.lock().unwrap() = Some(Arc::new(list));
}

// ---------------------------------------------------------------------------
// Pure parts.

/// One AX window as read.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Window server id; 0 when it has none (it can't be focused or pictured).
    pub id: u32,
    pub role: String,
    pub subrole: String,
    pub title: String,
    pub frame: Rect,
    pub minimized: bool,
}

fn is_standard(s: &Seen) -> bool {
    s.role == "AXWindow" && s.subrole == "AXStandardWindow"
}

/// The standard windows among those an app lists, in its order: one per
/// window server id, its standard description kept when a transient alias
/// (a sheet, a dialog) shares the id, and none without an id.
pub fn standard<T>(listed: Vec<(Seen, T)>) -> Vec<(Seen, T)> {
    let mut out: Vec<(Seen, T)> = Vec::with_capacity(listed.len());
    let mut at: HashMap<u32, usize> = HashMap::new();
    for (seen, extra) in listed {
        if seen.id == 0 {
            continue;
        }
        match at.get(&seen.id) {
            Some(&i) => {
                if is_standard(&seen) && !is_standard(&out[i].0) {
                    out[i] = (seen, extra);
                }
            }
            None => {
                at.insert(seen.id, out.len());
                out.push((seen, extra));
            }
        }
    }
    out.retain(|(s, _)| is_standard(s));
    out
}

/// Pairs each listed window with what was read of it. One that couldn't be
/// read (`None`) but is `known` from an earlier read, as the same element,
/// keeps that description: a passing failure (an app busy, the screen
/// locking) doesn't drop a window. Returns those, and how many listed
/// windows couldn't be read.
pub fn carry_over<T>(listed: Vec<(Option<Seen>, T)>, known: impl Fn(&T) -> Option<Seen>) -> (Vec<(Seen, T)>, usize) {
    let mut out = Vec::with_capacity(listed.len());
    let mut unreadable = 0;
    for (seen, extra) in listed {
        match seen {
            Some(seen) => out.push((seen, extra)),
            None => {
                unreadable += 1;
                if let Some(seen) = known(&extra) {
                    out.push((seen, extra));
                }
            }
        }
    }
    (out, unreadable)
}

/// Whether a look at the session finds the screen just unlocked (macOS
/// answers no window reads while it's locked, so then every app is read
/// again). `was` is what the last look found, `None` before the first.
pub fn just_unlocked(was: Option<bool>, locked: bool) -> bool {
    was == Some(true) && !locked
}

/// Whether a listed window shows: the window server has it ordered in, or
/// it's minimized, or its app is hidden (both order windows out).
pub fn shows(seen: &Seen, ordered_in: bool, app_hidden: bool) -> bool {
    ordered_in || seen.minimized || app_hidden
}

/// How long to wait before trying an app again after `tries` failures:
/// half a second, doubling, at most 30 seconds.
pub fn retry_after(tries: u32) -> Duration {
    let ms = 500u64.saturating_mul(1u64 << tries.saturating_sub(1).min(6));
    Duration::from_millis(ms.min(30_000))
}

/// What an AX notification asks of the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Read the app's windows again (one opened or closed, the app came
    /// forward, was hidden or shown).
    App = 0,
    /// Read the app's main window again.
    Main = 1,
    /// Read this window again (its title, frame or minimized changed).
    Window = 2,
    /// This window closed: drop it, and read the app again.
    Gone = 3,
}

impl Effect {
    fn from_data(data: usize) -> Effect {
        match data {
            1 => Effect::Main,
            2 => Effect::Window,
            3 => Effect::Gone,
            _ => Effect::App,
        }
    }
}

const APP_NOTIFICATIONS: [(&str, Effect); 6] = [
    ("AXWindowCreated", Effect::App),
    ("AXApplicationActivated", Effect::App),
    ("AXApplicationHidden", Effect::App),
    ("AXApplicationShown", Effect::App),
    ("AXMainWindowChanged", Effect::Main),
    ("AXFocusedWindowChanged", Effect::Main),
];

const WINDOW_NOTIFICATIONS: [(&str, Effect); 6] = [
    ("AXUIElementDestroyed", Effect::Gone),
    ("AXTitleChanged", Effect::Window),
    ("AXMoved", Effect::Window),
    ("AXResized", Effect::Window),
    ("AXWindowMiniaturized", Effect::Window),
    ("AXWindowDeminiaturized", Effect::Window),
];

// ---------------------------------------------------------------------------
// The reader, on a thread of its own.

/// Starts reading windows, once, in Managr's own process.
pub fn start() {
    let spawned = std::thread::Builder::new().name("managr-windows".into()).spawn(|| {
        let reader = RefCell::new(Reader::new());
        let block = RcBlock::new(move |_: *mut CFRunLoopTimer| {
            objc2::rc::autoreleasepool(|_| {
                if let Ok(mut r) = reader.try_borrow_mut() {
                    r.tick(Instant::now());
                }
            })
        });
        let timer = unsafe { CFRunLoopTimer::with_handler(None, CFAbsoluteTimeGetCurrent(), TICK.as_secs_f64(), 0, 0, Some(&block)) };
        let (Some(timer), Some(run_loop)) = (timer, CFRunLoop::current()) else {
            eprintln!("managr: windows: cannot start the reader's run loop");
            return;
        };
        run_loop.add_timer(Some(&timer), unsafe { kCFRunLoopCommonModes });
        CFRunLoop::run();
    });
    if let Err(e) = spawned {
        eprintln!("managr: windows: cannot start the reader: {e}");
    }
}

/// What observers noted since the last tick. Kept apart from the reader,
/// so a notification never finds it borrowed.
#[derive(Default)]
struct Noted {
    apps: HashSet<pid_t>,
    mains: HashSet<pid_t>,
    windows: Vec<(pid_t, AXUIElement)>,
    gone: Vec<(pid_t, AXUIElement)>,
}

struct Tracked {
    element: AXUIElement,
    seen: Seen,
}

struct App {
    bundle: String,
    name: String,
    element: AXUIElement,
    observer: Observer,
    windows: Vec<Tracked>,
    main: Option<u32>,
    rechecks: Vec<Instant>,
    /// Whether a failed read was logged (once per app).
    complained: bool,
    /// Reads in a row that found listed windows unreadable (an app busy
    /// or just started); each schedules another, less and less often.
    unreadable: u32,
}

/// An app not read yet: still launching, or not answering yet.
struct Waiting {
    tries: u32,
    next: Instant,
    /// Watches an app still launching; sets `launched` when it's done.
    launch: Option<ApplicationObservation>,
}

struct Reader {
    apps: HashMap<pid_t, App>,
    waiting: HashMap<pid_t, Waiting>,
    /// Running apps' pids, in launch order.
    order: Vec<pid_t>,
    noted: Rc<RefCell<Noted>>,
    /// Set by a launch observation (on whatever thread it fires).
    launched: Arc<AtomicBool>,
    ticks: u32,
    trusted: Option<bool>,
    last: Option<Vec<Window>>,
    /// The macOS Space shown at the last look.
    space: Option<u64>,
    /// Whether the screen was locked at the last look (`None` before it).
    locked: Option<bool>,
}

impl Reader {
    fn new() -> Self {
        Reader {
            apps: HashMap::new(),
            waiting: HashMap::new(),
            order: Vec::new(),
            noted: Rc::default(),
            launched: Arc::default(),
            ticks: 0,
            trusted: None,
            last: None,
            space: None,
            locked: None,
        }
    }

    fn tick(&mut self, now: Instant) {
        let first = self.ticks == 0;
        self.ticks = self.ticks.wrapping_add(1);
        let launched = self.launched.swap(false, Ordering::Relaxed);
        if launched {
            // An app finished launching: read the ones waiting on that now.
            for w in self.waiting.values_mut() {
                if w.launch.is_some() {
                    w.next = now;
                }
            }
        }
        let mut all = false;
        if first || self.ticks % APPS_EVERY == 0 || launched {
            all = self.sync_apps(now);
        }
        if self.locked == Some(true) {
            // macOS answers no reads of other apps' windows while the
            // screen is locked: keep what was read, and read every app
            // again once it's unlocked (`sync_apps`).
            *self.noted.borrow_mut() = Noted::default();
            if self.ticks == 30 {
                eprintln!("managr: windows: the screen is locked; reading windows once it's unlocked");
            }
            return;
        }
        let due: Vec<pid_t> = self.waiting.iter().filter(|(_, w)| w.next <= now).map(|(p, _)| *p).collect();
        for pid in due {
            self.try_track(pid, now);
        }
        let noted = std::mem::take(&mut *self.noted.borrow_mut());
        let mut apps = noted.apps;
        if all {
            apps.extend(self.apps.keys().copied());
        }
        for (pid, app) in &mut self.apps {
            let due = app.rechecks.partition_point(|t| *t <= now);
            if due > 0 {
                app.rechecks.drain(..due);
                apps.insert(*pid);
            }
        }
        let mut on_screen = None;
        for (pid, element) in noted.gone {
            if let Some(app) = self.apps.get_mut(&pid)
                && let Some(i) = app.windows.iter().position(|t| t.element == element)
            {
                let t = app.windows.remove(i);
                retire(&app.observer, &t.element);
            }
            apps.insert(pid);
        }
        for pid in &apps {
            self.read_app(*pid, &mut on_screen, now);
        }
        // A drag sends many moves a tick: read each window once.
        let mut windows: Vec<(pid_t, AXUIElement)> = Vec::with_capacity(noted.windows.len());
        for w in noted.windows {
            if !windows.contains(&w) {
                windows.push(w);
            }
        }
        for (pid, element) in windows {
            if !apps.contains(&pid) && self.read_window(pid, &element).is_err() {
                // Its element went stale: read the app afresh.
                self.read_app(pid, &mut on_screen, now);
            }
        }
        for pid in noted.mains {
            if !apps.contains(&pid)
                && let Some(app) = self.apps.get_mut(&pid)
            {
                app.main = main_window(&app.element);
            }
        }
        let list = self.snapshot();
        // Once, a few seconds in: what the reader found, for the log.
        if self.ticks == 30 && self.trusted == Some(true) {
            eprintln!("managr: windows: reading {} windows in {} apps ({} not answering yet)", list.len(), self.apps.len(), self.waiting.len());
        }
        if self.last.as_ref() != Some(&list) {
            publish(list.clone());
            self.last = Some(list);
        }
    }

    /// Follows apps launching and quitting, and the screen locking. True
    /// when every app is to be read again: the macOS Space changed
    /// (`AXWindows` lists only the current Space's windows), or the screen
    /// was just unlocked.
    fn sync_apps(&mut self, now: Instant) -> bool {
        let space = crate::pin::active_space();
        let switched = self.space.is_some() && self.space != Some(space);
        self.space = Some(space);
        let locked = crate::pin::screen_locked();
        let unlocked = just_unlocked(self.locked, locked);
        if self.locked.is_some() && self.locked != Some(locked) {
            eprintln!("managr: windows: the screen {}", if locked { "locked; reading no windows until it's unlocked" } else { "unlocked; reading windows again" });
        }
        self.locked = Some(locked);
        if unlocked {
            // Reads made while it locked found windows unreadable and
            // backed off: start afresh.
            for app in self.apps.values_mut() {
                app.unreadable = 0;
            }
            // Apps that failed to follow in the moment before the lock was
            // noticed: try them now, not after their backoff.
            for w in self.waiting.values_mut() {
                w.tries = 0;
                w.next = now;
            }
        }
        let trusted = rift_sys::accessibility::ax_is_trusted();
        if self.trusted != Some(trusted) {
            if !trusted {
                eprintln!("managr: windows: no Accessibility permission yet; reading no windows");
            }
            self.trusted = Some(trusted);
        }
        let own = std::process::id() as pid_t;
        let running: Vec<pid_t> = if trusted {
            rift_sys::app::running_apps(None)
                .filter(|(pid, info)| *pid != own && info.bundle_id.as_deref().is_some_and(|b| b != "com.apple.loginwindow"))
                .map(|(pid, _)| pid)
                .collect()
        } else {
            Vec::new()
        };
        let alive: HashSet<pid_t> = running.iter().copied().collect();
        let gone: Vec<pid_t> = self.apps.keys().filter(|p| !alive.contains(p)).copied().collect();
        for pid in gone {
            if let Some(app) = self.apps.remove(&pid) {
                drop_app(app);
            }
        }
        self.waiting.retain(|p, _| alive.contains(p));
        for pid in &running {
            if !self.apps.contains_key(pid) && !self.waiting.contains_key(pid) {
                self.waiting.insert(*pid, Waiting { tries: 0, next: now, launch: None });
            }
        }
        self.order = running;
        switched || unlocked
    }

    /// Starts following an app, or waits longer for it.
    fn try_track(&mut self, pid: pid_t, now: Instant) {
        let Some(mut wait) = self.waiting.remove(&pid) else { return };
        let Some(running) = NSRunningApplication::with_process_id(pid) else { return };
        if !running.isFinishedLaunching() {
            // Read it once it has launched; look again now and then anyway.
            if wait.launch.is_none() {
                let launched = self.launched.clone();
                wait.launch = Some(ApplicationObservation::new(running, LaunchProperty::FinishedLaunching, move || {
                    launched.store(true, Ordering::Relaxed);
                }));
            }
            wait.next = now + Duration::from_secs(2);
            self.waiting.insert(pid, wait);
            return;
        }
        let bundle = running.bundle_id().map(|b| b.to_string()).unwrap_or_default();
        let name = running.localized_name().map(|n| n.to_string()).unwrap_or_else(|| bundle.clone());
        match self.track(pid, bundle, name, now) {
            Ok(()) => {}
            Err(why) => {
                wait.tries += 1;
                wait.next = now + retry_after(wait.tries);
                wait.launch = None;
                if wait.tries == 6 {
                    eprintln!("managr: windows: {pid} doesn't answer yet ({why}); trying less often");
                }
                self.waiting.insert(pid, wait);
            }
        }
    }

    fn track(&mut self, pid: pid_t, bundle: String, name: String, now: Instant) -> Result<(), String> {
        let element = AXUIElement::application(pid);
        set_timeout(&element);
        // Electron and Chromium apps (Slack, VS Code) keep their tree off
        // until an assistive app asks. Other apps refuse the attribute.
        let _ = element.set_bool_attribute("AXManualAccessibility", true);
        let observer = Observer::new(pid).map_err(|e| format!("no observer: {e}"))?;
        let noted = Rc::downgrade(&self.noted);
        let observer = observer.install(move |element, data| {
            let Some(noted) = noted.upgrade() else { return };
            let Ok(mut n) = noted.try_borrow_mut() else { return };
            match Effect::from_data(data) {
                Effect::App => {
                    n.apps.insert(pid);
                }
                Effect::Main => {
                    n.mains.insert(pid);
                }
                Effect::Window => n.windows.push((pid, element)),
                Effect::Gone => n.gone.push((pid, element)),
            }
        });
        // Windows opening is what keeps the list whole: without it, the app
        // isn't ready (or never will be).
        let mut created = Err(String::new());
        for (n, effect) in APP_NOTIFICATIONS {
            let r = observer.add_notification_with_data(&element, n, effect as usize);
            if n == "AXWindowCreated" {
                created = r.map_err(|e| e.to_string());
            }
        }
        if let Err(e) = created {
            for (n, _) in APP_NOTIFICATIONS {
                let _ = observer.retire_notification(&element, n);
            }
            observer.uninstall();
            return Err(format!("cannot follow its windows: {e}"));
        }
        let mut app = App {
            bundle,
            name,
            element,
            observer,
            windows: Vec::new(),
            main: None,
            rechecks: RECHECKS.iter().map(|d| now + *d).collect(),
            complained: false,
            unreadable: 0,
        };
        match list_windows(&mut app, pid, &mut None) {
            Ok(unreadable) => app.note_unreadable(unreadable, now),
            Err(e) => {
                drop_app(app);
                return Err(format!("cannot list its windows: {e}"));
            }
        }
        self.apps.insert(pid, app);
        Ok(())
    }

    fn read_app(&mut self, pid: pid_t, on_screen: &mut Option<HashSet<u32>>, now: Instant) {
        let Some(app) = self.apps.get_mut(&pid) else { return };
        let read = list_windows(app, pid, on_screen);
        if let Ok(unreadable) = read {
            app.note_unreadable(unreadable, now);
        }
        if let Err(e) = read {
            // Keep what was read; quitting apps are dropped as they go.
            if !app.complained && !matches!(e, rift_sys::axuielement::Error::Ax(objc2_application_services::AXError::CannotComplete)) {
                app.complained = true;
                eprintln!("managr: windows: cannot read {}'s windows: {e}", app.name);
            }
        }
    }

    fn read_window(&mut self, pid: pid_t, element: &AXUIElement) -> Result<(), ()> {
        let Some(app) = self.apps.get_mut(&pid) else { return Ok(()) };
        let Some(t) = app.windows.iter_mut().find(|t| t.element == *element) else { return Ok(()) };
        let a = t.element.window_attributes().map_err(|_| ())?;
        t.seen.title = a.title;
        t.seen.frame = rect(a.frame);
        t.seen.minimized = a.minimized;
        Ok(())
    }

    fn snapshot(&self) -> Vec<Window> {
        let mut out = Vec::new();
        for pid in &self.order {
            let Some(app) = self.apps.get(pid) else { continue };
            for t in &app.windows {
                out.push(Window {
                    id: t.seen.id,
                    pid: *pid,
                    bundle: app.bundle.clone(),
                    app: app.name.clone(),
                    title: t.seen.title.clone(),
                    frame: t.seen.frame,
                    minimized: t.seen.minimized,
                    main: app.main == Some(t.seen.id),
                });
            }
        }
        out
    }
}

impl App {
    /// After a read that found `unreadable` listed windows it couldn't read
    /// (or that weren't on screen yet):
    /// another read soon, backing off, at most six in a row.
    fn note_unreadable(&mut self, unreadable: usize, now: Instant) {
        if unreadable == 0 {
            self.unreadable = 0;
        } else if self.unreadable < 6 {
            self.unreadable += 1;
            let at = now + retry_after(self.unreadable);
            let i = self.rechecks.partition_point(|t| *t <= at);
            self.rechecks.insert(i, at);
        }
    }
}

/// Reads an app's windows afresh, following new ones and letting go of
/// those gone (or whose element was replaced). Returns how many listed
/// windows couldn't be read.
fn list_windows(app: &mut App, pid: pid_t, on_screen: &mut Option<HashSet<u32>>) -> Result<usize, rift_sys::axuielement::Error> {
    let elements = app.element.windows()?;
    let mut read = Vec::with_capacity(elements.len());
    for element in elements {
        set_timeout(&element);
        let seen = element.window_attributes().ok().map(|a| {
            let id = WindowServerId::try_from(&element).map(|i| i.as_u32()).unwrap_or(0);
            Seen { id, role: a.role, subrole: a.subrole, title: a.title, frame: rect(a.frame), minimized: a.minimized }
        });
        read.push((seen, element));
    }
    let (listed, mut unreadable) = carry_over(read, |e| app.windows.iter().find(|t| t.element == *e).map(|t| t.seen.clone()));
    let mut chosen = standard(listed);
    if !chosen.is_empty() {
        let hidden = NSRunningApplication::with_process_id(pid).is_some_and(|r| r.isHidden());
        let shown = on_screen.get_or_insert_with(crate::pin::on_screen_windows);
        let before = chosen.len();
        chosen.retain(|(s, _)| shows(s, shown.contains(&s.id), hidden));
        // A window created before it's ordered in (an animated open, a slow
        // app): read again soon, as for one that couldn't be read.
        unreadable += before - chosen.len();
    }
    let mut old: Vec<Tracked> = std::mem::take(&mut app.windows);
    for (seen, element) in chosen {
        let kept = old.iter().position(|t| t.seen.id == seen.id).map(|i| old.remove(i));
        let element = match kept {
            Some(t) if t.element == element => t.element,
            other => {
                if let Some(t) = other {
                    retire(&app.observer, &t.element);
                }
                follow(&app.observer, &element);
                element
            }
        };
        app.windows.push(Tracked { element, seen });
    }
    for t in old {
        retire(&app.observer, &t.element);
    }
    app.main = main_window(&app.element);
    Ok(unreadable)
}

fn follow(observer: &Observer, element: &AXUIElement) {
    for (n, effect) in WINDOW_NOTIFICATIONS {
        let _ = observer.add_notification_with_data(element, n, effect as usize);
    }
}

fn retire(observer: &Observer, element: &AXUIElement) {
    for (n, _) in WINDOW_NOTIFICATIONS {
        let _ = observer.retire_notification(element, n);
    }
}

/// Lets go of an app: its windows' notifications and its own, and its
/// observer's place on this thread's run loop.
fn drop_app(app: App) {
    for t in &app.windows {
        retire(&app.observer, &t.element);
    }
    for (n, _) in APP_NOTIFICATIONS {
        let _ = app.observer.retire_notification(&app.element, n);
    }
    app.observer.uninstall();
}

fn main_window(app: &AXUIElement) -> Option<u32> {
    let w = app.main_window().ok()?;
    WindowServerId::try_from(&w).ok().map(|i| i.as_u32())
}

fn set_timeout(element: &AXUIElement) {
    let _ = unsafe { element.as_concrete_TypeRef().set_messaging_timeout(AX_TIMEOUT) };
}

fn rect(r: objc2_core_foundation::CGRect) -> Rect {
    Rect { x: r.origin.x, y: r.origin.y, width: r.size.width, height: r.size.height }
}

/// For `managr --windows`: what each step of a read finds, per app (no
/// titles): AX windows listed, with ids, standard, on screen.
pub fn diagnose() {
    objc2::rc::autoreleasepool(|_| {
        let shown = crate::pin::on_screen_windows();
        println!("trusted: {}, screen locked: {}, on screen: {} windows", rift_sys::accessibility::ax_is_trusted(), crate::pin::screen_locked(), shown.len());
        for (pid, info) in rift_sys::app::running_apps(None) {
            let app = AXUIElement::application(pid);
            set_timeout(&app);
            let list = match app.windows() {
                Ok(l) => l,
                Err(e) => {
                    println!("  {:?}: windows() failed: {e}", info.bundle_id);
                    continue;
                }
            };
            let mut ids = 0;
            let mut std = 0;
            let mut on = 0;
            let mut attrs_failed = 0;
            for w in &list {
                let id = WindowServerId::try_from(w).map(|i| i.as_u32()).unwrap_or(0);
                ids += (id != 0) as usize;
                on += shown.contains(&id) as usize;
                match w.window_attributes() {
                    Ok(a) => std += (a.role == "AXWindow" && a.subrole == "AXStandardWindow") as usize,
                    Err(_) => attrs_failed += 1,
                }
            }
            if !list.is_empty() {
                println!("  {:?}: {} listed, {ids} with ids, {std} standard, {on} on screen, {attrs_failed} unreadable", info.bundle_id, list.len());
            }
            let probe = std::env::var("MANAGR_PROBE").unwrap_or_else(|_| "com.apple.finder".into());
            if info.bundle_id.as_deref() == Some(probe.as_str()) {
                probe_raw(&app, &list);
            }
        }
    });
}

/// For `managr --windows`: the raw AXError of each read, for one app
/// (`MANAGR_PROBE`, a bundle id; Finder by default).
fn probe_raw(app: &AXUIElement, list: &[AXUIElement]) {
    use objc2_application_services::AXError;
    use objc2_core_foundation::{CFString, CFType};
    fn code(element: &AXUIElement, name: &str) -> AXError {
        let attr = CFString::from_str(name);
        let mut value: *const CFType = std::ptr::null();
        let status = unsafe { element.as_concrete_TypeRef().copy_attribute_value(&attr, std::ptr::NonNull::from(&mut value)) };
        if !value.is_null() {
            drop(unsafe { objc2_core_foundation::CFRetained::from_raw(std::ptr::NonNull::new(value as *mut CFType).unwrap()) });
        }
        status
    }
    let names = ["AXRole", "AXTitle", "AXWindows", "AXMainWindow", "AXFocusedWindow"];
    println!("    app: {}", names.iter().map(|n| format!("{n}={:?}", code(app, n))).collect::<Vec<_>>().join(" "));
    let main = app.main_window();
    let mut probes: Vec<(&str, AXUIElement)> = list.iter().take(3).map(|w| ("listed", w.clone())).collect();
    if let Ok(m) = main {
        probes.push(("main", m));
    }
    for (from, w) in probes {
        let mut id = 0;
        let got = unsafe { rift_sys::skylight::_AXUIElementGetWindow(w.raw_ptr().as_ptr(), &mut id) };
        let names = ["AXRole", "AXSubrole", "AXTitle", "AXFrame", "AXPosition", "AXSize", "AXMinimized"];
        println!("    {from}: GetWindow={got:?} id={id} {}", names.iter().map(|n| format!("{n}={:?}", code(&w, n))).collect::<Vec<_>>().join(" "));
        match w.window_attributes() {
            Ok(_) => println!("    {from}: window_attributes ok"),
            Err(e) => println!("    {from}: window_attributes {e}"),
        }
    }
}

// ---------------------------------------------------------------------------
// Bringing a window forward.

/// Raises a window (by its window server id) and activates its app, off
/// the caller's thread. False when no window read has that id.
pub fn raise(id: u32) -> bool {
    let Some(pid) = latest().iter().find(|w| w.id == id).map(|w| w.pid) else { return false };
    std::thread::spawn(move || {
        objc2::rc::autoreleasepool(|_| {
            let app = AXUIElement::application(pid);
            set_timeout(&app);
            let Ok(list) = app.windows() else { return };
            let Some(window) = list.into_iter().find(|w| WindowServerId::try_from(w).is_ok_and(|i| i.as_u32() == id)) else { return };
            set_timeout(&window);
            if window.minimized().unwrap_or(false) {
                let _ = window.set_bool_attribute("AXMinimized", false);
            }
            let _ = window.raise();
            let _ = window.set_bool_attribute("AXMain", true);
            // Through Accessibility first: macOS can refuse a background
            // app's plain activate.
            if app.set_bool_attribute("AXFrontmost", true).is_err()
                && let Some(running) = NSRunningApplication::with_process_id(pid)
            {
                #[allow(deprecated)]
                let _ = running.activateWithOptions(objc2_app_kit::NSApplicationActivationOptions::empty());
            }
        })
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: u32, subrole: &str) -> Seen {
        Seen { id, role: "AXWindow".into(), subrole: subrole.into(), title: format!("{id} {subrole}"), frame: Rect::default(), minimized: false }
    }

    #[test]
    fn keeps_standard_windows_in_order() {
        let got = standard(vec![(seen(3, "AXStandardWindow"), 'a'), (seen(1, "AXStandardWindow"), 'b')]);
        assert_eq!(got.iter().map(|(s, x)| (s.id, *x)).collect::<Vec<_>>(), vec![(3, 'a'), (1, 'b')]);
    }

    #[test]
    fn a_transient_alias_gives_way_to_its_standard_window() {
        // A sheet listed first under the window's own id.
        let got = standard(vec![(seen(7, "AXDialog"), "alias"), (seen(9, "AXStandardWindow"), "other"), (seen(7, "AXStandardWindow"), "real")]);
        assert_eq!(got.iter().map(|(s, x)| (s.id, *x)).collect::<Vec<_>>(), vec![(7, "real"), (9, "other")]);
        // The first standard description of an id wins over a later one.
        let got = standard(vec![(seen(7, "AXStandardWindow"), "first"), (seen(7, "AXStandardWindow"), "second")]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, "first");
    }

    #[test]
    fn drops_dialogs_menus_and_windows_without_an_id() {
        let mut menu = seen(4, "AXStandardWindow");
        menu.role = "AXMenu".into();
        let got = standard(vec![(seen(2, "AXDialog"), ()), (seen(0, "AXStandardWindow"), ()), (menu, ()), (seen(5, "AXFloatingWindow"), ())]);
        assert!(got.is_empty());
    }

    #[test]
    fn ordered_out_windows_show_only_minimized_or_hidden() {
        let mut w = seen(1, "AXStandardWindow");
        assert!(shows(&w, true, false));
        // A closed Electron window still listed.
        assert!(!shows(&w, false, false));
        assert!(shows(&w, false, true));
        w.minimized = true;
        assert!(shows(&w, false, false));
    }

    #[test]
    fn a_known_window_outlasts_a_failed_read() {
        let known = |e: &&str| (*e == "a").then(|| seen(1, "AXStandardWindow"));
        // "a" was read before; "b" is new and couldn't be read; "c" reads.
        let (got, unreadable) = carry_over(vec![(None, "a"), (None, "b"), (Some(seen(3, "AXStandardWindow")), "c")], known);
        assert_eq!(got.iter().map(|(s, x)| (s.id, *x)).collect::<Vec<_>>(), vec![(1, "a"), (3, "c")]);
        assert_eq!(unreadable, 2);
        // A fresh read wins over what was known.
        let (got, unreadable) = carry_over(vec![(Some(seen(9, "AXStandardWindow")), "a")], known);
        assert_eq!((got[0].0.id, unreadable), (9, 0));
    }

    #[test]
    fn unlocking_the_screen_reads_every_app_again() {
        assert!(just_unlocked(Some(true), false));
        // Locked at the first look, or still locked, or never locked: no.
        assert!(!just_unlocked(None, false));
        assert!(!just_unlocked(None, true));
        assert!(!just_unlocked(Some(true), true));
        assert!(!just_unlocked(Some(false), false));
        assert!(!just_unlocked(Some(false), true));
    }

    #[test]
    fn retries_back_off_to_half_a_minute() {
        assert_eq!(retry_after(1), Duration::from_millis(500));
        assert_eq!(retry_after(2), Duration::from_secs(1));
        assert_eq!(retry_after(3), Duration::from_secs(2));
        assert_eq!(retry_after(7), Duration::from_secs(30));
        assert_eq!(retry_after(100), Duration::from_secs(30));
    }

    #[test]
    fn notifications_say_what_to_read() {
        for (_, e) in APP_NOTIFICATIONS.iter().chain(WINDOW_NOTIFICATIONS.iter()) {
            assert_eq!(Effect::from_data(*e as usize), *e);
        }
        assert_eq!(Effect::from_data(99), Effect::App);
        assert!(WINDOW_NOTIFICATIONS.iter().any(|(n, e)| *n == "AXUIElementDestroyed" && *e == Effect::Gone));
    }
}
