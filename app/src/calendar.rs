//! Calendar events through EventKit: every calendar the Calendar app shows,
//! read without the Calendar app running. macOS asks once for access.

use std::sync::mpsc;

use block2::RcBlock;
use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub title: String,
    /// Seconds since 1970.
    pub start: f64,
    pub end: f64,
    #[serde(rename = "allDay")]
    pub all_day: bool,
    pub calendar: String,
    /// The calendar's color, as `#rrggbb`.
    pub color: String,
    pub location: Option<String>,
}

#[link(name = "EventKit", kind = "framework")]
unsafe extern "C" {}

/// One store for the app's life: EventKit wants it kept, and access is
/// per store.
fn store() -> *mut AnyObject {
    thread_local! {
        static STORE: *mut AnyObject = unsafe {
            let store: *mut AnyObject = msg_send![objc2::class!(EKEventStore), alloc];
            msg_send![store, init]
        };
    }
    STORE.with(|s| *s)
}

/// Asks for full access the first time; afterwards answers at once.
fn ensure_access(store: *mut AnyObject) -> Result<(), String> {
    // EKAuthorizationStatusFullAccess = 3 (macOS 14+); Authorized was 3 too.
    let status: isize = unsafe { msg_send![objc2::class!(EKEventStore), authorizationStatusForEntityType: 0usize] };
    match status {
        3 => return Ok(()),
        1 | 2 => return Err("Sidestep isn't allowed to read your calendars (System Settings › Privacy & Security › Calendars)".into()),
        _ => {}
    }
    let (tx, rx) = mpsc::channel::<bool>();
    let block = RcBlock::new(move |granted: Bool, _error: *mut AnyObject| {
        let _ = tx.send(granted.as_bool());
    });
    unsafe {
        let _: () = msg_send![store, requestFullAccessToEventsWithCompletion: &*block];
    }
    match rx.recv() {
        Ok(true) => Ok(()),
        _ => Err("Calendar access wasn't allowed".into()),
    }
}

/// Events that overlap `[from, to)` (seconds since 1970), in start order.
/// Blocks (the first time, until the person answers macOS's question); call it
/// off the main thread.
pub fn events(from: f64, to: f64) -> Result<Vec<Event>, String> {
    // EventKit objects belong to the thread that made the store.
    let (tx, rx) = mpsc::channel();
    worker().send(Box::new(move || {
        let _ = tx.send(objc2::rc::autoreleasepool(|_| read(from, to)));
    })).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

type Job = Box<dyn FnOnce() + Send>;

fn worker() -> &'static mpsc::Sender<Job> {
    static TX: std::sync::OnceLock<mpsc::Sender<Job>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("sidestep-calendar".into())
            .spawn(move || {
                for job in rx {
                    job();
                }
            })
            .expect("cannot start the calendar thread");
        tx
    })
}

fn read(from: f64, to: f64) -> Result<Vec<Event>, String> {
    let store = store();
    ensure_access(store)?;
    let mut out = Vec::new();
    unsafe {
        let start: *mut AnyObject = msg_send![objc2::class!(NSDate), dateWithTimeIntervalSince1970: from];
        let end: *mut AnyObject = msg_send![objc2::class!(NSDate), dateWithTimeIntervalSince1970: to];
        let none: *mut AnyObject = std::ptr::null_mut();
        let predicate: *mut AnyObject =
            msg_send![store, predicateForEventsWithStartDate: start, endDate: end, calendars: none];
        let list: *mut AnyObject = msg_send![store, eventsMatchingPredicate: predicate];
        if list.is_null() {
            return Ok(out);
        }
        let n: usize = msg_send![list, count];
        for i in 0..n {
            let e: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let time = |sel_start: bool| -> f64 {
                let d: *mut AnyObject = if sel_start { msg_send![e, startDate] } else { msg_send![e, endDate] };
                if d.is_null() { 0. } else { msg_send![d, timeIntervalSince1970] }
            };
            let title: *mut AnyObject = msg_send![e, title];
            let all_day: bool = msg_send![e, isAllDay];
            let location: *mut AnyObject = msg_send![e, location];
            let cal: *mut AnyObject = msg_send![e, calendar];
            let (calendar, color) = if cal.is_null() {
                (String::new(), String::new())
            } else {
                let name: *mut AnyObject = msg_send![cal, title];
                let color: *mut AnyObject = msg_send![cal, color];
                (text(name), hex_of(color))
            };
            out.push(Event {
                title: text(title),
                start: time(true),
                end: time(false),
                all_day,
                calendar,
                color,
                location: Some(text(location)).filter(|l| !l.is_empty()),
            });
        }
    }
    out.sort_by(|a, b| (!a.all_day, a.start).partial_cmp(&(!b.all_day, b.start)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

unsafe fn text(s: *mut AnyObject) -> String {
    if s.is_null() {
        return String::new();
    }
    let utf8: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    if utf8.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned() }
}

/// An NSColor as `#rrggbb` (sRGB).
unsafe fn hex_of(color: *mut AnyObject) -> String {
    if color.is_null() {
        return String::new();
    }
    unsafe {
        let space: *mut AnyObject = msg_send![objc2::class!(NSColorSpace), sRGBColorSpace];
        let c: *mut AnyObject = msg_send![color, colorUsingColorSpace: space];
        if c.is_null() {
            return String::new();
        }
        let (r, g, b): (f64, f64, f64) = (msg_send![c, redComponent], msg_send![c, greenComponent], msg_send![c, blueComponent]);
        let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
        format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
    }
}
