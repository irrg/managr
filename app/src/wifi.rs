//! The Wi-Fi network's name, through CoreWLAN. macOS gives it only to apps
//! with Location access, which Managr asks for (CoreLocation) the first
//! time a mod wants the name, never at launch. Managr never reads where
//! you are.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::NSString;

use crate::permissions::Status;

#[link(name = "CoreLocation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreWLAN", kind = "framework")]
unsafe extern "C" {}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    static NSDefaultRunLoopMode: &'static NSString;
}

/// CLAuthorizationStatus as a permission status: 0 not determined,
/// 1 restricted, 2 denied, 3 always, 4 when in use.
pub fn status_of(raw: i32) -> Status {
    match raw {
        0 => Status::NotAsked,
        3 | 4 => Status::Allowed,
        _ => Status::Denied,
    }
}

/// Whether this process may use Location, without asking.
pub fn location() -> Status {
    let Some(class) = AnyClass::get(c"CLLocationManager") else { return Status::Unknown };
    let raw: i32 = unsafe { msg_send![class, authorizationStatus] };
    status_of(raw)
}

/// The network's name; None when Location isn't allowed (asked for the
/// first time here), Wi-Fi isn't connected, or macOS won't say. Blocks
/// briefly; call it off the main thread.
pub fn name() -> Option<String> {
    match location() {
        Status::Allowed => ssid(),
        Status::NotAsked => {
            ask();
            None
        }
        _ => None,
    }
}

fn ssid() -> Option<String> {
    let class = AnyClass::get(c"CWWiFiClient")?;
    autoreleasepool(|_| unsafe {
        let client: *mut AnyObject = msg_send![class, sharedWiFiClient];
        if client.is_null() {
            return None;
        }
        let interface: *mut AnyObject = msg_send![client, interface];
        if interface.is_null() {
            return None;
        }
        let ssid: *mut NSString = msg_send![interface, ssid];
        if ssid.is_null() {
            return None;
        }
        let name = (*ssid).to_string();
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_string())
    })
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ManagrLocationDelegate"]
    struct Delegate;

    impl Delegate {
        // The answer to the question: noted in the log. Preferences reads
        // the status itself.
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn changed(&self, _manager: *mut AnyObject) {
            eprintln!("managr: Location is now {}", location().label());
        }
    }
);

static ASKED: AtomicBool = AtomicBool::new(false);

/// Asks macOS for Location "when in use", once per run. Core Location
/// wants its manager on a thread with a run loop, kept alive: one of its
/// own, so a helper (whose main thread serves its socket) can ask too.
fn ask() {
    if ASKED.swap(true, Ordering::SeqCst) {
        return;
    }
    let started = std::thread::Builder::new().name("managr-location".into()).spawn(|| unsafe {
        let Some(class) = AnyClass::get(c"CLLocationManager") else { return };
        let manager: *mut AnyObject = msg_send![class, new];
        let delegate: Retained<Delegate> = msg_send![Delegate::alloc(), init];
        let _: () = msg_send![manager, setDelegate: &*delegate];
        let _: () = msg_send![manager, requestWhenInUseAuthorization];
        // Kept for the process's life (the manager is never released).
        std::mem::forget(delegate);
        // A port keeps the run loop running when nothing else is in it.
        let run_loop: *mut AnyObject = msg_send![objc2::class!(NSRunLoop), currentRunLoop];
        let port: *mut AnyObject = msg_send![objc2::class!(NSMachPort), port];
        let _: () = msg_send![run_loop, addPort: port, forMode: NSDefaultRunLoopMode];
        let _: () = msg_send![run_loop, run];
    });
    if let Err(e) = started {
        eprintln!("managr: cannot ask for Location: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorization_reads_as_statuses() {
        assert_eq!(status_of(0), Status::NotAsked);
        assert_eq!(status_of(1), Status::Denied);
        assert_eq!(status_of(2), Status::Denied);
        assert_eq!(status_of(3), Status::Allowed);
        assert_eq!(status_of(4), Status::Allowed);
    }
}
