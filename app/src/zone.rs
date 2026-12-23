//! Time zones for mods (`zoneTime()`): the mod runtime has no `Intl`, so a
//! world clock asks macOS's time zone database (NSTimeZone, through the
//! Foundation Managr already links) for a zone's offset at a moment.

use objc2::msg_send;
use objc2::runtime::AnyObject;

/// A zone at a moment: its offset from UTC in minutes (ahead positive),
/// abbreviation ("EDT", "GMT+9"), whether daylight saving time is on,
/// and its name as macOS knows it ("Asia/Tokyo").
#[derive(Debug, PartialEq)]
pub struct ZoneTime {
    pub offset: f64,
    pub abbreviation: String,
    pub dst: bool,
    pub name: String,
}

/// Whether a zone name is shaped like one in the database ("Asia/Tokyo",
/// "America/Argentina/Buenos_Aires", "Etc/GMT+5", "UTC"): checked before
/// macOS is asked.
pub fn plausible(zone: &str) -> bool {
    (1..=64).contains(&zone.len())
        && zone.starts_with(|c: char| c.is_ascii_alphabetic())
        && zone.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
        && !zone.contains("//")
        && !zone.ends_with('/')
}

fn text(s: *mut AnyObject) -> String {
    if s.is_null() {
        return String::new();
    }
    let utf8: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    if utf8.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(utf8) }.to_string_lossy().into_owned() }
}

/// Zone `zone` (None: this Mac's) at `at_ms` (milliseconds since 1970,
/// UTC). An error for a name macOS doesn't know or a moment that isn't a
/// finite number.
pub fn zone_time(zone: Option<&str>, at_ms: f64) -> Result<ZoneTime, String> {
    if !at_ms.is_finite() {
        return Err("zoneTime(): at must be a time in milliseconds, like Date.now()".into());
    }
    if let Some(z) = zone
        && !plausible(z)
    {
        return Err(format!("zoneTime(): {z:?} isn't a time zone name (names look like \"Asia/Tokyo\")"));
    }
    objc2::rc::autoreleasepool(|_| unsafe {
        let tz: *mut AnyObject = match zone {
            Some(z) => {
                let name = objc2_foundation::NSString::from_str(z);
                msg_send![objc2::class!(NSTimeZone), timeZoneWithName: &*name]
            }
            None => msg_send![objc2::class!(NSTimeZone), localTimeZone],
        };
        if tz.is_null() {
            return Err(format!("zoneTime(): macOS doesn't know the time zone {:?}", zone.unwrap_or_default()));
        }
        let date: *mut AnyObject = msg_send![objc2::class!(NSDate), dateWithTimeIntervalSince1970: at_ms / 1000.0];
        let seconds: isize = msg_send![tz, secondsFromGMTForDate: date];
        let dst: bool = msg_send![tz, isDaylightSavingTimeForDate: date];
        let abbreviation: *mut AnyObject = msg_send![tz, abbreviationForDate: date];
        let name: *mut AnyObject = msg_send![tz, name];
        Ok(ZoneTime { offset: seconds as f64 / 60.0, abbreviation: text(abbreviation), dst, name: text(name) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_before_macos_is_asked() {
        for ok in ["Asia/Tokyo", "America/Argentina/Buenos_Aires", "Etc/GMT+5", "UTC", "America/Port-au-Prince"] {
            assert!(plausible(ok), "{ok}");
        }
        for bad in ["", "/etc/passwd", "../x", "Asia//Tokyo", "Asia/", "Asia Tokyo", "Asia/Tōkyō", &"A".repeat(65)] {
            assert!(!plausible(bad), "{bad}");
        }
    }

    #[test]
    fn offsets_and_daylight_saving_come_from_macos() {
        // 2026-01-15 and 2026-07-15, 12:00 UTC.
        let (winter, summer) = (1_768_478_400_000.0, 1_784_116_800_000.0);
        let tokyo = zone_time(Some("Asia/Tokyo"), summer).unwrap();
        assert_eq!((tokyo.offset, tokyo.dst, tokyo.name.as_str()), (540.0, false, "Asia/Tokyo"));
        let ny = zone_time(Some("America/New_York"), winter).unwrap();
        assert_eq!((ny.offset, ny.dst), (-300.0, false));
        let ny = zone_time(Some("America/New_York"), summer).unwrap();
        assert_eq!((ny.offset, ny.dst), (-240.0, true));
        assert_eq!(ny.abbreviation, "EDT");
        assert_eq!(zone_time(Some("Asia/Kolkata"), winter).unwrap().offset, 330.0);
        assert!(zone_time(Some("UTC"), winter).unwrap().offset == 0.0);
        assert!(!zone_time(None, winter).unwrap().name.is_empty());
        assert!(zone_time(Some("Mars/Olympus_Mons"), winter).unwrap_err().contains("doesn't know"));
        assert!(zone_time(Some("../etc"), winter).is_err());
        assert!(zone_time(Some("UTC"), f64::NAN).is_err());
    }
}
