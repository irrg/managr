//! One-off pictures of windows, for previews, through ScreenCaptureKit.
//! Needs Screen Recording permission; macOS asks the first time.
//!
//! Pictures are kept in memory and served to mods by the asset loader as
//! `windows/<window id>-<n>.png`: a new name for each capture, so GPUI's
//! image cache never shows an old one.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

use block2::RcBlock;
use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use objc2_foundation::NSRect;

#[link(name = "ScreenCaptureKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

/// Whether Managr may capture the screen, without asking.
pub fn allowed() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// A capture: where mods load it from, and its size in pixels.
#[derive(Debug, Clone)]
pub struct Shot {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

fn store() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    static STORE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// The PNG for an asset path, if it's a capture.
pub fn asset(path: &str) -> Option<Vec<u8>> {
    path.starts_with("windows/").then(|| store().lock().unwrap().get(path).cloned()).flatten()
}

/// A window's picture as PNG bytes (where it's taken: a mod's helper app).
pub fn png(id: u32, max_width: f64) -> Result<Vec<u8>, String> {
    capture(id, max_width).map(|p| p.0)
}

/// Keeps a window's picture for mods to draw, the window's newest only.
pub fn keep(id: u32, png: Vec<u8>) -> Result<Shot, String> {
    let png = Png(png);
    let (width, height) = png_size(&png.0).ok_or("the capture isn't a PNG")?;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = format!("windows/{id}-{n}.png");
    let mut store = store().lock().unwrap();
    // Only the newest picture of each window is kept.
    store.retain(|k, _| !k.starts_with(&format!("windows/{id}-")));
    store.insert(path.clone(), png.0);
    Ok(Shot { path, width, height })
}

struct Png(Vec<u8>);

fn capture(id: u32, max_width: f64) -> Result<Png, String> {
    // Find the window among what can be shared.
    struct Send(*mut AnyObject);
    unsafe impl std::marker::Send for Send {}
    let (tx2, rx2) = mpsc::channel::<Result<Send, String>>();
    let content_block = RcBlock::new(move |content: *mut AnyObject, error: *mut AnyObject| {
        let _ = tx2.send(if content.is_null() {
            Err(unsafe { describe(error) })
        } else {
            unsafe {
                let _: *mut AnyObject = msg_send![content, retain];
            }
            Ok(Send(content))
        });
    });
    unsafe {
        let _: () = msg_send![
            objc2::class!(SCShareableContent),
            getShareableContentExcludingDesktopWindows: Bool::YES,
            onScreenWindowsOnly: Bool::NO,
            completionHandler: &*content_block
        ];
    }
    let content = rx2.recv_timeout(Duration::from_secs(5)).map_err(|_| "Screen Recording didn't answer".to_string())??.0;

    let result = unsafe {
        let windows: *mut AnyObject = msg_send![content, windows];
        let n: usize = msg_send![windows, count];
        let mut found: *mut AnyObject = std::ptr::null_mut();
        for i in 0..n {
            let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let wid: u32 = msg_send![w, windowID];
            if wid == id {
                found = w;
                break;
            }
        }
        if found.is_null() {
            Err("that window can't be captured (minimized, or gone)".to_string())
        } else {
            shoot(found, max_width)
        }
    };
    unsafe {
        let _: () = msg_send![content, release];
    }
    result
}

unsafe fn shoot(window: *mut AnyObject, max_width: f64) -> Result<Png, String> {
    unsafe {
        let frame: NSRect = msg_send![window, frame];
        let (w, h) = (frame.size.width.max(1.), frame.size.height.max(1.));
        // Retina pixels, but no wider than asked.
        let scale = (max_width / w).min(2.);
        let filter: *mut AnyObject = msg_send![objc2::class!(SCContentFilter), alloc];
        let filter: *mut AnyObject = msg_send![filter, initWithDesktopIndependentWindow: window];
        let config: *mut AnyObject = msg_send![objc2::class!(SCStreamConfiguration), new];
        let _: () = msg_send![config, setWidth: (w * scale).round() as usize];
        let _: () = msg_send![config, setHeight: (h * scale).round() as usize];
        let _: () = msg_send![config, setShowsCursor: Bool::NO];
        let _: () = msg_send![config, setIgnoreShadowsSingleWindow: Bool::YES];

        let (tx, rx) = mpsc::channel::<Result<Vec<u8>, String>>();
        let block = RcBlock::new(move |image: *mut AnyObject, error: *mut AnyObject| {
            let _ = tx.send(if image.is_null() { Err(describe(error)) } else { encode(image) });
        });
        let _: () = msg_send![
            objc2::class!(SCScreenshotManager),
            captureImageWithFilter: filter,
            configuration: config,
            completionHandler: &*block
        ];
        let out = rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "the capture didn't finish".to_string())?;
        let _: () = msg_send![filter, release];
        let _: () = msg_send![config, release];
        out.map(Png)
    }
}

/// A CGImage as PNG bytes, through NSBitmapImageRep.
unsafe fn encode(image: *mut AnyObject) -> Result<Vec<u8>, String> {
    unsafe {
        let rep: *mut AnyObject = msg_send![objc2::class!(NSBitmapImageRep), alloc];
        let rep: *mut AnyObject = msg_send![rep, initWithCGImage: image];
        if rep.is_null() {
            return Err("cannot read the capture".into());
        }
        let props: *mut AnyObject = msg_send![objc2::class!(NSDictionary), dictionary];
        // NSBitmapImageFileTypePNG = 4
        let data: *mut AnyObject = msg_send![rep, representationUsingType: 4usize, properties: props];
        let out = if data.is_null() {
            Err("cannot encode the capture".into())
        } else {
            let len: usize = msg_send![data, length];
            let bytes: *const u8 = msg_send![data, bytes];
            Ok(std::slice::from_raw_parts(bytes, len).to_vec())
        };
        let _: () = msg_send![rep, release];
        out
    }
}

unsafe fn describe(error: *mut AnyObject) -> String {
    if error.is_null() {
        return "no picture".into();
    }
    unsafe {
        let d: *mut AnyObject = msg_send![error, localizedDescription];
        let utf8: *const std::ffi::c_char = msg_send![d, UTF8String];
        if utf8.is_null() { "capture failed".into() } else { std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

/// Width and height from a PNG's header.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    Some((be(&png[16..20]), be(&png[20..24])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_png_size() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&400u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((640, 400)));
        assert_eq!(png_size(b"nope"), None);
    }

    #[test]
    fn only_captures_are_served() {
        store().lock().unwrap().insert("windows/7-0.png".into(), vec![1, 2]);
        assert_eq!(asset("windows/7-0.png"), Some(vec![1, 2]));
        assert_eq!(asset("icons/play.svg"), None);
    }
}
