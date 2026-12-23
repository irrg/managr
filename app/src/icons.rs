//! App icons as PNGs for GPUI, looked up by bundle id through NSWorkspace.

use std::collections::HashMap;

use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSRect, NSString};

/// Where mods find an app's icon, rendered for drawing `points` wide:
/// `image(appIcon(bundle, 40)).size(40)`. Drawn at the size it was rendered
/// for, it stays sharp; shrunk a lot, GPUI's sampling makes it jagged.
pub fn asset_path(bundle_id: &str, points: f64) -> String {
    format!("app-icons/{bundle_id}@{}.png", points.round().clamp(8., 512.) as u32)
}

/// The PNG for an asset path, if it's an app icon (see [`asset_path`]).
/// NSImage renders it at the screen's scale (2 pixels a point on Retina).
pub fn asset(path: &str) -> Option<Vec<u8>> {
    // An app without an icon is asked again after a while: it may be one
    // just made (a launchable mod's, launchable.rs).
    static CACHE: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (Option<Vec<u8>>, std::time::Instant)>>> = std::sync::LazyLock::new(Default::default);
    let name = path.strip_prefix("app-icons/")?.strip_suffix(".png")?;
    let (bundle, points) = match name.rsplit_once('@') {
        Some((b, p)) => (b, p.parse::<f64>().ok()?.clamp(8., 512.)),
        None => (name, 64.),
    };
    if bundle.is_empty() || bundle.contains('/') {
        return None;
    }
    if let Some((hit, at)) = CACHE.lock().unwrap().get(name)
        && (hit.is_some() || at.elapsed() < std::time::Duration::from_secs(5))
    {
        return hit.clone();
    }
    let made = png(bundle, points);
    CACHE.lock().unwrap().insert(name.to_string(), (made.clone(), std::time::Instant::now()));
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

/// A mod's icon (a Lucide name) as an .icns for its app's bundle: the
/// glyph on Managr's dark rounded square (pin::icon_picture), drawn by
/// AppKit at each size Finder, the Dock and Spotlight ask for. None for an
/// icon Managr doesn't ship.
pub fn mod_icns(icon: &str) -> Option<Vec<u8>> {
    let picture = crate::pin::icon_picture(icon)?;
    // (type, pixels): PNG entries, which every macOS since 10.7 reads.
    const SIZES: [(&[u8; 4], f64); 10] = [
        (b"icp4", 16.),
        (b"icp5", 32.),
        (b"ic11", 32.),
        (b"ic12", 64.),
        (b"ic07", 128.),
        (b"ic13", 256.),
        (b"ic08", 256.),
        (b"ic14", 512.),
        (b"ic09", 512.),
        (b"ic10", 1024.),
    ];
    let mut entries = Vec::new();
    for (kind, pixels) in SIZES {
        entries.push((kind, drawn_png(&picture, pixels)?));
    }
    Some(icns(&entries))
}

/// An .icns file from (type, PNG) entries: "icns", the file's length, then
/// each entry's type, its length (with its 8-byte header) and its PNG.
pub fn icns(entries: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let total = 8 + entries.iter().map(|(_, png)| 8 + png.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&(total as u32).to_be_bytes());
    for (kind, png) in entries {
        out.extend_from_slice(*kind);
        out.extend_from_slice(&((8 + png.len()) as u32).to_be_bytes());
        out.extend_from_slice(png);
    }
    out
}

/// An SVG drawn into a square bitmap exactly `pixels` wide, as a PNG.
fn drawn_png(svg: &str, pixels: f64) -> Option<Vec<u8>> {
    unsafe {
        let data = objc2_foundation::NSData::with_bytes(svg.as_bytes());
        let image: *mut AnyObject = msg_send![objc2::class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: &*data];
        if image.is_null() {
            return None;
        }
        let n = pixels as isize;
        let planes: *mut *mut u8 = std::ptr::null_mut();
        let space = NSString::from_str("NSDeviceRGBColorSpace");
        let rep: *mut AnyObject = msg_send![objc2::class!(NSBitmapImageRep), alloc];
        let rep: *mut AnyObject = msg_send![rep,
            initWithBitmapDataPlanes: planes,
            pixelsWide: n,
            pixelsHigh: n,
            bitsPerSample: 8isize,
            samplesPerPixel: 4isize,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: &*space,
            bytesPerRow: 0isize,
            bitsPerPixel: 0isize];
        if rep.is_null() {
            let _: () = msg_send![image, release];
            return None;
        }
        let context: *mut AnyObject = msg_send![objc2::class!(NSGraphicsContext), graphicsContextWithBitmapImageRep: rep];
        let _: () = msg_send![objc2::class!(NSGraphicsContext), saveGraphicsState];
        let _: () = msg_send![objc2::class!(NSGraphicsContext), setCurrentContext: context];
        let rect = NSRect::new(objc2_foundation::NSPoint::new(0., 0.), objc2_foundation::NSSize::new(pixels, pixels));
        let whole = NSRect::new(objc2_foundation::NSPoint::new(0., 0.), objc2_foundation::NSSize::new(0., 0.));
        const SOURCE_OVER: usize = 2; // NSCompositingOperationSourceOver
        let _: () = msg_send![image, drawInRect: rect, fromRect: whole, operation: SOURCE_OVER, fraction: 1.0f64];
        let _: () = msg_send![objc2::class!(NSGraphicsContext), restoreGraphicsState];
        let props: *mut AnyObject = msg_send![objc2::class!(NSDictionary), dictionary];
        const PNG: usize = 4; // NSBitmapImageFileTypePNG
        let png: *mut AnyObject = msg_send![rep, representationUsingType: PNG, properties: props];
        let out = (!png.is_null()).then(|| {
            let len: usize = msg_send![png, length];
            let bytes: *const std::ffi::c_void = msg_send![png, bytes];
            std::slice::from_raw_parts(bytes.cast::<u8>(), len).to_vec()
        });
        let _: () = msg_send![rep, release];
        let _: () = msg_send![image, release];
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_paths_round_and_clamp() {
        assert_eq!(asset_path("com.apple.Safari", 40.4), "app-icons/com.apple.Safari@40.png");
        assert_eq!(asset_path("x", 2.0), "app-icons/x@8.png");
        assert_eq!(asset_path("x", 9000.0), "app-icons/x@512.png");
    }

    #[test]
    fn other_paths_are_not_icons() {
        assert_eq!(asset("icons/pin.svg"), None);
        assert_eq!(asset("app-icons/@40.png"), None);
        assert_eq!(asset("app-icons/../x@40.png"), None);
        assert_eq!(asset("app-icons/x@big.png"), None);
    }

    #[test]
    fn icns_files_have_a_header_and_an_entry_per_size() {
        let file = icns(&[(b"ic07", vec![1, 2, 3]), (b"ic10", vec![4])]);
        assert_eq!(&file[..4], b"icns");
        assert_eq!(u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize, file.len());
        assert_eq!(&file[8..12], b"ic07");
        assert_eq!(u32::from_be_bytes(file[12..16].try_into().unwrap()), 11);
        assert_eq!(&file[19..23], b"ic10");
    }

    #[test]
    fn a_mods_icon_draws_at_every_size() {
        let file = mod_icns("wifi").expect("drawn");
        assert_eq!(&file[..4], b"icns");
        // The 1024-pixel PNG, as AppKit drew it: its IHDR says 1024 wide.
        let at = file.windows(4).position(|w| w == b"ic10").unwrap();
        let png = &file[at + 8..];
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1024);
        assert!(mod_icns("no-such-icon").is_none());
    }
}
