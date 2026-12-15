//! App icons as PNGs for GPUI, looked up by bundle id through NSWorkspace.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Image, ImageFormat};
use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSRect, NSString};

/// Pixel size of the rendered icon: 2x the rail's 28pt icons.
const PIXELS: f64 = 64.0;

#[derive(Default)]
pub struct Icons(HashMap<String, Option<Arc<Image>>>);

impl Icons {
    /// The app's icon, rendered once and cached (misses are cached too).
    pub fn get(&mut self, bundle_id: &str) -> Option<Arc<Image>> {
        self.0
            .entry(bundle_id.to_string())
            .or_insert_with(|| png(bundle_id, PIXELS).map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes))))
            .clone()
    }
}

/// Where mods find an app's icon: `image(appIcon(bundle))`.
pub fn asset_path(bundle_id: &str) -> String {
    format!("app-icons/{bundle_id}.png")
}

/// Mods' icons: 128 pixels, 2x the largest icon size. Rendered once each.
const ASSET_PIXELS: f64 = 128.0;

/// The PNG for an asset path, if it's an app icon (see [`asset_path`]).
pub fn asset(path: &str) -> Option<Vec<u8>> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<HashMap<String, Option<Vec<u8>>>>> = std::sync::LazyLock::new(Default::default);
    let bundle = path.strip_prefix("app-icons/")?.strip_suffix(".png")?;
    if bundle.is_empty() || bundle.contains('/') {
        return None;
    }
    if let Some(hit) = CACHE.lock().unwrap().get(bundle) {
        return hit.clone();
    }
    let made = png(bundle, ASSET_PIXELS);
    CACHE.lock().unwrap().insert(bundle.to_string(), made.clone());
    made
}

fn png(bundle_id: &str, pixels: f64) -> Option<Vec<u8>> {
    unsafe {
        let workspace: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
        let id = NSString::from_str(bundle_id);
        let url: *mut AnyObject = msg_send![workspace, URLForApplicationWithBundleIdentifier: &*id];
        if url.is_null() {
            return None;
        }
        let path: *mut AnyObject = msg_send![url, path];
        let icon: *mut AnyObject = msg_send![workspace, iconForFile: path];
        if icon.is_null() {
            return None;
        }
        let mut rect = NSRect::new(objc2_foundation::NSPoint::new(0., 0.), objc2_foundation::NSSize::new(pixels, pixels));
        let none: *mut AnyObject = std::ptr::null_mut();
        let cg: *mut std::ffi::c_void =
            msg_send![icon, CGImageForProposedRect: &mut rect, context: none, hints: none];
        if cg.is_null() {
            return None;
        }
        let rep: *mut AnyObject = msg_send![objc2::class!(NSBitmapImageRep), alloc];
        let rep: *mut AnyObject = msg_send![rep, initWithCGImage: cg];
        if rep.is_null() {
            return None;
        }
        let props: *mut AnyObject = msg_send![objc2::class!(NSDictionary), dictionary];
        const PNG: usize = 4; // NSBitmapImageFileTypePNG
        let data: *mut AnyObject = msg_send![rep, representationUsingType: PNG, properties: props];
        let _: () = msg_send![rep, release];
        if data.is_null() {
            return None;
        }
        let len: usize = msg_send![data, length];
        let bytes: *const u8 = msg_send![data, bytes];
        Some(std::slice::from_raw_parts(bytes, len).to_vec())
    }
}
