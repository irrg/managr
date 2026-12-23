//! The public IP address, for `publicIP()` (decision 0033): one HTTPS
//! request to Cloudflare's trace page (`https://1.1.1.1/cdn-cgi/trace`),
//! whose plain-text answer has an `ip=` line. Through NSURLSession, the
//! way the Mac's other requests go (its proxy and VPN settings), with an
//! ephemeral session: no cookies, cache or credentials, no redirects
//! followed, 5 s at most, 4 KB at most. Nothing is kept: the address goes
//! back to the mod and nowhere else, and is never logged.

use std::net::IpAddr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use block2::Block;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, class, define_class, msg_send};
use objc2_foundation::NSString;

/// The one place asked. Fixed: no setting or argument changes it.
pub const URL: &str = "https://1.1.1.1/cdn-cgi/trace";
const HOST: &str = "1.1.1.1";
/// The answer is about 300 bytes; anything past this is refused.
pub const MAX_BYTES: usize = 4096;
/// Seconds for the whole request, connecting included.
const TIMEOUT: f64 = 5.0;
/// Asked again sooner than this: refused (a mod in a loop).
const SPACING: Duration = Duration::from_secs(1);
/// Neutral: no version, device or person in it.
const USER_AGENT: &str = "Managr";

/// The address in a trace answer: its one `ip=` line, if that's an IPv4
/// or IPv6 address. None for anything else (an answer too big, not
/// text, without the line or with two).
pub fn parse(body: &[u8]) -> Option<IpAddr> {
    if body.len() > MAX_BYTES {
        return None;
    }
    let text = std::str::from_utf8(body).ok()?;
    let mut found = None;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("ip=") {
            if found.is_some() {
                return None;
            }
            found = Some(value.trim().parse::<IpAddr>().ok()?);
        }
    }
    found
}

/// What `publicIP()` answers for an address.
pub fn answer(ip: IpAddr, at_ms: f64) -> serde_json::Value {
    let family = if ip.is_ipv4() { "IPv4" } else { "IPv6" };
    serde_json::json!({ "ip": ip.to_string(), "family": family, "at": at_ms })
}

/// Why an ask came back without an address, in words for the log (never
/// with the address in them).
#[derive(Debug, PartialEq)]
pub enum Failure {
    TooSoon,
    TimedOut,
    Network(isize),
    Redirected,
    Status(isize),
    WrongHost,
    TooBig,
    Unreadable,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::TooSoon => write!(f, "asked again too soon"),
            Failure::TimedOut => write!(f, "no answer in {TIMEOUT} s"),
            Failure::Network(code) => write!(f, "network error {code}"),
            Failure::Redirected => write!(f, "the answer was a redirect, not followed"),
            Failure::Status(code) => write!(f, "HTTP status {code}"),
            Failure::WrongHost => write!(f, "the answer came from somewhere else"),
            Failure::TooBig => write!(f, "the answer was over {MAX_BYTES} bytes"),
            Failure::Unreadable => write!(f, "the answer had no address in it"),
        }
    }
}

/// What the request ended with, as the delegate saw it.
#[derive(Debug, Default)]
struct Outcome {
    body: Vec<u8>,
    too_big: bool,
    redirected: bool,
    status: Option<isize>,
    host: Option<String>,
    error: Option<isize>,
}

/// The address, from what the request ended with.
fn judge(o: &Outcome) -> Result<IpAddr, Failure> {
    if o.too_big {
        return Err(Failure::TooBig);
    }
    if o.redirected {
        return Err(Failure::Redirected);
    }
    if let Some(code) = o.error {
        // NSURLErrorTimedOut.
        return Err(if code == -1001 { Failure::TimedOut } else { Failure::Network(code) });
    }
    if o.host.as_deref() != Some(HOST) {
        return Err(Failure::WrongHost);
    }
    match o.status {
        Some(200) => {}
        Some(code) => return Err(Failure::Status(code)),
        None => return Err(Failure::Unreadable),
    }
    parse(&o.body).ok_or(Failure::Unreadable)
}

/// When the last ask ended; held while one is in flight, so asks never
/// overlap.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether an ask may start at `now`, after one that ended at `last`.
fn may_ask(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|l| now.duration_since(l) >= SPACING)
}

/// Asks Cloudflare once. Blocks for up to about 5 s; call it off the main
/// thread. An ask while another is in flight, or under a second after the
/// last one ended, is refused at once (no thread waits its turn).
pub fn ask() -> Result<IpAddr, Failure> {
    let mut last = match LAST.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return Err(Failure::TooSoon),
    };
    if !may_ask(*last, Instant::now()) {
        return Err(Failure::TooSoon);
    }
    let outcome = request();
    *last = Some(Instant::now());
    drop(last);
    judge(&outcome?)
}

pub struct Ivars {
    body: Mutex<Vec<u8>>,
    too_big: AtomicBool,
    redirected: AtomicBool,
    done: Mutex<Option<mpsc::Sender<Outcome>>>,
}

define_class!(
    // The session's delegate: refuses redirects, caps the body, and hands
    // back what the request ended with.
    #[unsafe(super(NSObject))]
    #[name = "ManagrPublicIPDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    impl Delegate {
        // A nil request: the redirect isn't followed, and the 3xx is the
        // answer (refused in judge()).
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(&self, _session: *mut AnyObject, _task: *mut AnyObject, _response: *mut AnyObject, _request: *mut AnyObject, handler: &Block<dyn Fn(*mut AnyObject)>) {
            self.ivars().redirected.store(true, Ordering::SeqCst);
            handler.call((std::ptr::null_mut(),));
        }

        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn data(&self, _session: *mut AnyObject, task: *mut AnyObject, data: *mut AnyObject) {
            if data.is_null() {
                return;
            }
            let mut body = self.ivars().body.lock().unwrap_or_else(|e| e.into_inner());
            let (len, bytes): (usize, *const std::ffi::c_void) = unsafe { (msg_send![data, length], msg_send![data, bytes]) };
            if body.len() + len > MAX_BYTES {
                self.ivars().too_big.store(true, Ordering::SeqCst);
                let _: () = unsafe { msg_send![task, cancel] };
                return;
            }
            if len > 0 && !bytes.is_null() {
                body.extend_from_slice(unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len) });
            }
        }

        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn complete(&self, _session: *mut AnyObject, task: *mut AnyObject, error: *mut AnyObject) {
            let mut o = Outcome {
                body: std::mem::take(&mut *self.ivars().body.lock().unwrap_or_else(|e| e.into_inner())),
                too_big: self.ivars().too_big.load(Ordering::SeqCst),
                redirected: self.ivars().redirected.load(Ordering::SeqCst),
                ..Outcome::default()
            };
            unsafe {
                if !error.is_null() {
                    o.error = Some(msg_send![error, code]);
                }
                let response: *mut AnyObject = msg_send![task, response];
                if !response.is_null() {
                    let http: bool = msg_send![response, isKindOfClass: class!(NSHTTPURLResponse)];
                    if http {
                        o.status = Some(msg_send![response, statusCode]);
                    }
                    let url: *mut AnyObject = msg_send![response, URL];
                    if !url.is_null() {
                        let host: *mut NSString = msg_send![url, host];
                        let scheme: *mut NSString = msg_send![url, scheme];
                        let https = !scheme.is_null() && (*scheme).to_string() == "https";
                        if https && !host.is_null() {
                            o.host = Some((*host).to_string());
                        }
                    }
                }
            }
            if let Some(tx) = self.ivars().done.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = tx.send(o);
            }
        }
    }
);

impl Delegate {
    fn new(done: mpsc::Sender<Outcome>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            body: Mutex::new(Vec::new()),
            too_big: AtomicBool::new(false),
            redirected: AtomicBool::new(false),
            done: Mutex::new(Some(done)),
        });
        unsafe { msg_send![super(this), init] }
    }
}

/// The request itself: an ephemeral session that keeps and sends nothing
/// of yours, one GET, waited on for the timeout and a little more.
fn request() -> Result<Outcome, Failure> {
    let (tx, rx) = mpsc::channel();
    autoreleasepool(|_| unsafe {
        let none: *mut AnyObject = std::ptr::null_mut();
        let config: *mut AnyObject = msg_send![class!(NSURLSessionConfiguration), ephemeralSessionConfiguration];
        let _: () = msg_send![config, setTimeoutIntervalForRequest: TIMEOUT];
        let _: () = msg_send![config, setTimeoutIntervalForResource: TIMEOUT];
        let _: () = msg_send![config, setWaitsForConnectivity: false];
        // NSHTTPCookieAcceptPolicyNever, and no stores of any kind.
        let _: () = msg_send![config, setHTTPCookieAcceptPolicy: 1usize];
        let _: () = msg_send![config, setHTTPShouldSetCookies: false];
        let _: () = msg_send![config, setHTTPCookieStorage: none];
        let _: () = msg_send![config, setURLCache: none];
        let _: () = msg_send![config, setURLCredentialStorage: none];
        // NSURLRequestReloadIgnoringLocalAndRemoteCacheData.
        let _: () = msg_send![config, setRequestCachePolicy: 4usize];
        let delegate = Delegate::new(tx);
        // A nil queue: the session makes a serial one of its own.
        let session: *mut AnyObject = msg_send![class!(NSURLSession), sessionWithConfiguration: config, delegate: &*delegate, delegateQueue: none];
        let url: *mut AnyObject = msg_send![class!(NSURL), URLWithString: &*NSString::from_str(URL)];
        let request: *mut AnyObject = msg_send![class!(NSMutableURLRequest), requestWithURL: url, cachePolicy: 4usize, timeoutInterval: TIMEOUT];
        let _: () = msg_send![request, setHTTPShouldHandleCookies: false];
        for (field, value) in [("User-Agent", USER_AGENT), ("Accept", "text/plain"), ("Accept-Language", "en")] {
            let _: () = msg_send![request, setValue: &*NSString::from_str(value), forHTTPHeaderField: &*NSString::from_str(field)];
        }
        let task: *mut AnyObject = msg_send![session, dataTaskWithRequest: request];
        let _: () = msg_send![task, resume];
        let got = rx.recv_timeout(Duration::from_secs_f64(TIMEOUT + 1.0));
        // Ends the task if it's still going, and releases the delegate.
        let _: () = msg_send![session, invalidateAndCancel];
        got.map_err(|_| Failure::TimedOut)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACE: &str = "fl=123f45\nh=1.1.1.1\nip=203.0.113.7\nts=1766500000.123\nvisit_scheme=https\nuag=Managr\ncolo=AMS\nsliver=none\nhttp=http/2\nloc=NL\ntls=TLSv1.3\nsni=off\nwarp=off\ngateway=off\nrbi=off\nkex=X25519\n";

    #[test]
    fn a_trace_gives_its_address() {
        assert_eq!(parse(TRACE.as_bytes()), Some("203.0.113.7".parse().unwrap()));
        assert_eq!(parse(b"ip=203.0.113.7\r\nts=1\r\n"), Some("203.0.113.7".parse().unwrap()));
    }

    #[test]
    fn ipv6_addresses_are_read() {
        let ip = parse(b"h=1.1.1.1\nip=2001:db8::1\nts=1\n").unwrap();
        assert_eq!(ip, "2001:db8::1".parse::<IpAddr>().unwrap());
        assert_eq!(answer(ip, 5.0), serde_json::json!({ "ip": "2001:db8::1", "family": "IPv6", "at": 5.0 }));
        let v4 = answer("203.0.113.7".parse().unwrap(), 5.0);
        assert_eq!(v4["family"], "IPv4");
    }

    #[test]
    fn junk_gives_nothing() {
        for junk in [
            &b""[..],
            b"<html>hello</html>",
            b"ip=",
            b"ip=not an address",
            b"ip=203.0.113.7<script>",
            b"ip=999.1.1.1",
            b"ip=fe80::1%en0",
            b"xip=203.0.113.7",
            b" ip=203.0.113.7",
            b"ip=203.0.113.7\nip=198.51.100.1\n",
            b"\xff\xfeip=203.0.113.7",
        ] {
            assert_eq!(parse(junk), None, "{:?}", String::from_utf8_lossy(junk));
        }
    }

    #[test]
    fn oversized_answers_give_nothing() {
        let mut big = TRACE.as_bytes().to_vec();
        big.resize(MAX_BYTES + 1, b'x');
        assert_eq!(parse(&big), None);
        let mut fits = b"ip=203.0.113.7\n".to_vec();
        fits.resize(MAX_BYTES, b'x');
        assert!(parse(&fits).is_some());
    }

    #[test]
    fn only_a_plain_200_from_cloudflare_counts() {
        let ok = || Outcome { body: TRACE.as_bytes().to_vec(), status: Some(200), host: Some(HOST.into()), ..Outcome::default() };
        assert_eq!(judge(&ok()), Ok("203.0.113.7".parse().unwrap()));
        assert_eq!(judge(&Outcome { redirected: true, ..ok() }), Err(Failure::Redirected));
        assert_eq!(judge(&Outcome { too_big: true, ..ok() }), Err(Failure::TooBig));
        assert_eq!(judge(&Outcome { status: Some(302), ..ok() }), Err(Failure::Status(302)));
        assert_eq!(judge(&Outcome { host: Some("example.com".into()), ..ok() }), Err(Failure::WrongHost));
        assert_eq!(judge(&Outcome { host: None, ..ok() }), Err(Failure::WrongHost));
        assert_eq!(judge(&Outcome { error: Some(-1001), ..ok() }), Err(Failure::TimedOut));
        assert_eq!(judge(&Outcome { error: Some(-1009), ..ok() }), Err(Failure::Network(-1009)));
        assert_eq!(judge(&Outcome { body: b"nope".to_vec(), ..ok() }), Err(Failure::Unreadable));
    }

    #[test]
    fn asks_are_spaced() {
        let now = Instant::now();
        assert!(may_ask(None, now));
        assert!(!may_ask(Some(now), now));
        assert!(may_ask(Some(now), now + SPACING));
    }
}
