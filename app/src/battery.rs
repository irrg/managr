//! The battery's charge, through IOKit's power sources.

use std::ffi::c_void;

use objc2::msg_send;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSCopyPowerSourcesList(blob: *const c_void) -> *const c_void;
    fn IOPSGetPowerSourceDescription(blob: *const c_void, source: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: f64,
    pub charging: bool,
    pub plugged: bool,
}

/// The internal battery, or None on a Mac without one.
pub fn read() -> Option<Battery> {
    autoreleasepool(|_| unsafe {
        let blob = IOPSCopyPowerSourcesInfo();
        if blob.is_null() {
            return None;
        }
        let list = IOPSCopyPowerSourcesList(blob);
        let mut found = None;
        if !list.is_null() {
            // CFArray and CFDictionary are NSArray and NSDictionary.
            let array = list as *mut AnyObject;
            let count: usize = msg_send![array, count];
            for i in 0..count {
                let source: *mut AnyObject = msg_send![array, objectAtIndex: i];
                let desc = IOPSGetPowerSourceDescription(blob, source as *const c_void) as *mut AnyObject;
                if desc.is_null() || text(desc, "Type").as_deref() != Some("InternalBattery") {
                    continue;
                }
                let current = number(desc, "Current Capacity");
                let max = number(desc, "Max Capacity").filter(|m| *m > 0.0).unwrap_or(100.0);
                let Some(current) = current else { continue };
                found = Some(Battery {
                    percent: (current / max * 100.0).round().clamp(0.0, 100.0),
                    charging: number(desc, "Is Charging").unwrap_or(0.0) != 0.0,
                    plugged: text(desc, "Power Source State").as_deref() == Some("AC Power"),
                });
                break;
            }
            CFRelease(list);
        }
        CFRelease(blob);
        found
    })
}

unsafe fn value(dict: *mut AnyObject, key: &str) -> *mut AnyObject {
    let key = NSString::from_str(key);
    unsafe { msg_send![dict, objectForKey: &*key] }
}

unsafe fn number(dict: *mut AnyObject, key: &str) -> Option<f64> {
    let v = unsafe { value(dict, key) };
    let is_number: bool = !v.is_null() && unsafe { msg_send![v, isKindOfClass: objc2::class!(NSNumber)] };
    is_number.then(|| unsafe { msg_send![v, doubleValue] })
}

unsafe fn text(dict: *mut AnyObject, key: &str) -> Option<String> {
    let v = unsafe { value(dict, key) };
    let is_string: bool = !v.is_null() && unsafe { msg_send![v, isKindOfClass: objc2::class!(NSString)] };
    is_string.then(|| unsafe { &*(v as *const NSString) }.to_string())
}
