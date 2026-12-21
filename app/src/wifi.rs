//! Wi-Fi through CoreWLAN: the network's name, and the link's details
//! (signal, channel, speed). macOS gives the name only to apps with
//! Location access, which Managr asks for (CoreLocation) the first time a
//! mod wants the name (`wifiName()`), never at launch. Managr never reads
//! where you are.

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

/// The Wi-Fi link: what CoreWLAN says about the interface while it's
/// joined to a network.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Only when asked for and Location is already allowed.
    pub ssid: Option<String>,
    pub rssi: i64,
    pub noise: i64,
    pub channel: i64,
    pub band: Option<&'static str>,
    pub width: Option<u32>,
    pub tx_rate: f64,
    pub security: &'static str,
    pub interface: String,
}

/// CWChannelBand as GHz: "2.4", "5", "6".
pub fn band_of(raw: isize) -> Option<&'static str> {
    match raw {
        1 => Some("2.4"),
        2 => Some("5"),
        3 => Some("6"),
        _ => None,
    }
}

/// CWChannelWidth in MHz.
pub fn width_of(raw: isize) -> Option<u32> {
    match raw {
        1 => Some(20),
        2 => Some(40),
        3 => Some(80),
        4 => Some(160),
        _ => None,
    }
}

/// CWSecurity in words.
pub fn security_of(raw: isize) -> &'static str {
    match raw {
        0 => "None",
        1 => "WEP",
        2 => "WPA Personal",
        3 => "WPA/WPA2 Personal",
        4 => "WPA2 Personal",
        5 => "Personal",
        6 => "Dynamic WEP",
        7 => "WPA Enterprise",
        8 => "WPA/WPA2 Enterprise",
        9 => "WPA2 Enterprise",
        10 => "Enterprise",
        11 => "WPA3 Personal",
        12 => "WPA3 Enterprise",
        13 => "WPA2/WPA3 Personal",
        14 => "Enhanced Open",
        15 => "Enhanced Open (transition)",
        _ => "Unknown",
    }
}

/// The Wi-Fi link, or None when Wi-Fi is off or not joined. `with_name`:
/// include the network's name, if Location is already allowed (this never
/// asks). Blocks briefly; call it off the main thread.
pub fn link(with_name: bool) -> Option<Link> {
    let class = AnyClass::get(c"CWWiFiClient")?;
    let mut link = autoreleasepool(|_| unsafe {
        let client: *mut AnyObject = msg_send![class, sharedWiFiClient];
        if client.is_null() {
            return None;
        }
        let interface: *mut AnyObject = msg_send![client, interface];
        if interface.is_null() {
            return None;
        }
        // Not joined: no channel, and no signal.
        let channel: *mut AnyObject = msg_send![interface, wlanChannel];
        let rssi: isize = msg_send![interface, rssiValue];
        if channel.is_null() || rssi == 0 {
            return None;
        }
        let name: *mut NSString = msg_send![interface, interfaceName];
        let noise: isize = msg_send![interface, noiseMeasurement];
        let tx_rate: f64 = msg_send![interface, transmitRate];
        let security: isize = msg_send![interface, security];
        let number: isize = msg_send![channel, channelNumber];
        let band: isize = msg_send![channel, channelBand];
        let width: isize = msg_send![channel, channelWidth];
        Some(Link {
            ssid: None,
            rssi: rssi as i64,
            noise: noise as i64,
            channel: number as i64,
            band: band_of(band),
            width: width_of(width),
            tx_rate,
            security: security_of(security),
            interface: if name.is_null() { String::new() } else { (*name).to_string() },
        })
    })?;
    if with_name && location() == Status::Allowed {
        link.ssid = ssid();
    }
    Some(link)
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

    #[test]
    fn channels_and_security_read_as_words() {
        assert_eq!(band_of(1), Some("2.4"));
        assert_eq!(band_of(2), Some("5"));
        assert_eq!(band_of(3), Some("6"));
        assert_eq!(band_of(0), None);
        assert_eq!(width_of(3), Some(80));
        assert_eq!(width_of(0), None);
        assert_eq!(security_of(4), "WPA2 Personal");
        assert_eq!(security_of(11), "WPA3 Personal");
        assert_eq!(security_of(0), "None");
        assert_eq!(security_of(isize::MAX), "Unknown");
    }
}
