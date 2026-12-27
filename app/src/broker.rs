//! Per-mod permissions for mods you add (built-in ones use Managr's, see
//! privileged.rs): what such a mod does that macOS asks permission for
//! (AppleScript, browser tabs, calendar events, window pictures) runs in a
//! background helper app of that mod's own (`brokers/Managr <Title>.app` in
//! Application Support, `dev.irrg.managr.mod.<mod>`), so macOS asks for,
//! and System Settings lists, "Managr Music" rather than Managr. The
//! mod still draws in Managr (or its tile): only the call crosses over.
//!
//! The helper runs `managr --broker <mod> <pid>`: it answers on a socket
//! (`brokers/<mod>.sock`), one JSON request per line and one answer per
//! line, and quits when the process that started it does. It's started
//! with `open` (LaunchServices), so macOS charges what it does to it, not
//! to whoever started it.
//!
//! Managr answers the same requests on a socket of its own
//! (`brokers/.managr.sock`), for built-in mods running in tiles, whose
//! process isn't Managr's.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn dir() -> PathBuf {
    crate::mods::support().join("brokers")
}

fn socket(name: &str) -> PathBuf {
    dir().join(format!("{name}.sock"))
}

/// A mod name fit for a file and a bundle id.
fn safe(name: &str) -> Option<String> {
    let ok = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| name.replace('_', "-"))
}

/// Asks the mod's helper to do `request`, starting it if it isn't
/// running, waiting at most `timeout` for the answer (default 60 s).
/// Blocks; call it off the main thread.
pub fn call_within(name: &str, request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    let id = safe(name).ok_or_else(|| format!("no permissions for a mod named {name:?}"))?;
    // A built-in's old helper (from before 0021) is never started again.
    if crate::mods::is_trusted(name) {
        return Err(format!("{name} is built in: it uses Managr's permissions"));
    }
    if let Some(other) = crate::mods::id_clash(name) {
        return Err(crate::mods::id_clash_message(name, &other));
    }
    let stream = match UnixStream::connect(socket(&id)) {
        Ok(s) => s,
        Err(_) => {
            // One caller starts it; the others find it answering.
            let _turn = crate::pin::lock_file(&dir().join(format!("{id}.start.lock")), true);
            // Removed while this waited (Remove holds the lock): no helper.
            if !crate::mods::user_dir().join(name).join("mod.json").is_file() {
                return Err(format!("you have no mod called {name}"));
            }
            if UnixStream::connect(socket(&id)).is_err() {
                start(name, &id)?;
            }
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                match UnixStream::connect(socket(&id)) {
                    Ok(s) => break s,
                    Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
                    Err(e) => return Err(format!("{name}'s helper didn't start: {e}")),
                }
            }
        }
    };
    exchange(stream, &request, timeout).map_err(|e| if e.is_empty() { format!("{name}'s helper gave no answer") } else { e })
}

/// Sends one request and reads its answer ("" when there was none).
fn exchange(stream: UnixStream, request: &Value, timeout: Option<Duration>) -> Result<Value, String> {
    let _ = stream.set_read_timeout(Some(timeout.unwrap_or(Duration::from_secs(60))));
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(writer, "{request}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(|e| e.to_string())?;
    let answer: Value = serde_json::from_str(&line).map_err(|_| String::new())?;
    match answer.get("error").and_then(|e| e.as_str()) {
        Some(e) => Err(e.to_string()),
        None => Ok(answer.get("ok").cloned().unwrap_or(Value::Null)),
    }
}

/// This process is Managr itself (not a tile or a helper).
static IN_MANAGR: AtomicBool = AtomicBool::new(false);

fn managr_socket() -> PathBuf {
    // In a folder of its own, yours only, so the socket is never open to
    // others, not even between bind and chmod.
    dir().join(".managr").join("managr.sock")
}

/// Makes `path` a folder only you can open, and checks it is.
fn private_dir(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let m = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let uid = unsafe { libc::getuid() };
    if !m.is_dir() || m.uid() != uid || m.mode() & 0o077 != 0 {
        return Err(format!("{} isn't a folder only you can open", path.display()));
    }
    Ok(())
}

/// Whether this process is Managr (it answers tiles on its socket), not a
/// tile or a helper.
pub fn in_managr() -> bool {
    IN_MANAGR.load(Ordering::SeqCst)
}

/// Does `request` with Managr's own permissions: here when this is
/// Managr, else over Managr's socket (a built-in mod in a tile).
pub fn call_managr(mod_name: &str, mut request: Value, timeout: Option<Duration>) -> Result<Value, String> {
    if IN_MANAGR.load(Ordering::SeqCst) {
        return handle(&request);
    }
    // Managr checks which mod asks, and what it may do, itself.
    request["mod"] = Value::from(mod_name);
    let stream = UnixStream::connect(managr_socket()).map_err(|_| "Managr isn't running".to_string())?;
    exchange(stream, &request, timeout).map_err(|e| if e.is_empty() { "Managr gave no answer".into() } else { e })
}

/// In Managr: answers built-in mods' tiles on Managr's socket. Only a
/// tile's helper app Managr made (signed like Managr) is answered, and
/// only for the mod it runs.
pub fn serve_managr() {
    IN_MANAGR.store(true, Ordering::SeqCst);
    let path = managr_socket();
    if let Err(e) = path.parent().ok_or_else(String::new).and_then(private_dir) {
        eprintln!("managr: cannot answer tiles' calls: {e}");
        return;
    }
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("managr: cannot answer tiles' calls: {e}");
            return;
        }
    };
    // Yours only (the folder already is).
    use std::os::unix::fs::PermissionsExt;
    if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
        eprintln!("managr: cannot make the tiles' socket private: {e}");
        return;
    }
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let tile = match peer::tile_of(&stream) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("managr: refused a call on Managr's socket: {e}");
                        return;
                    }
                };
                let Ok(mut writer) = stream.try_clone() else { return };
                let Ok(kept) = stream.try_clone() else { return };
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    // A tile offering to draw itself for `managr shot`
                    // (shot.rs): kept, and asked over this connection from
                    // now on. Only for the mod the tile runs.
                    if let Some(name) = crate::shot::offered(&line) {
                        if safe(&name).is_none() || tile_id(&name) != tile {
                            eprintln!("managr: the {tile} tile offered shots of mod {name:?}");
                            return;
                        }
                        crate::shot::keep_tile(tile, kept);
                        return;
                    }
                    // Managr never leaves over a refusal.
                    let (answer, _) = answer(&line, |r| for_tile(&tile, r, &peer::DECLARED).and_then(|()| handle(r)), |_| true);
                    if writeln!(writer, "{answer}").is_err() {
                        return;
                    }
                }
            });
        }
    });
}

/// In a tile: a connection to Managr's socket for `managr shot`, once the
/// process on the other end is Managr's own program (caller_is_managr), so
/// a tile's picture goes to Managr and nothing else.
pub fn managr_for_shots() -> Result<UnixStream, String> {
    let stream = UnixStream::connect(managr_socket()).map_err(|_| "Managr isn't running".to_string())?;
    caller_is_managr(&stream)?;
    Ok(stream)
}

/// A tile's id from its mod's name, as tile.rs names its helper app.
pub fn tile_id(mod_name: &str) -> String {
    mod_name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// Ok if the tile `tile` (its helper's id) may make request `r`: it names
/// the mod the tile runs, a trusted one, which declares what `r` needs.
/// Never takes the tile's word for it.
fn for_tile(tile: &str, r: &Value, declared_by: &dyn Fn(&str) -> Option<Vec<String>>) -> Result<(), String> {
    let name = r.get("mod").and_then(|m| m.as_str()).unwrap_or_default();
    if safe(name).is_none() || tile_id(name) != tile {
        eprintln!("managr: the {tile} tile asked for mod {name:?}");
        return Err(format!("the {tile} tile can't ask for {name:?}"));
    }
    let declared = declared_by(name).ok_or_else(|| format!("{name} isn't a built-in mod: it uses its own helper"))?;
    crate::privileged::check(name, &declared, r)
}

/// Who's on the other end of Managr's socket.
mod peer {
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;

    /// A trusted mod's declared capabilities; None when it isn't trusted now.
    pub static DECLARED: fn(&str) -> Option<Vec<String>> = |name| {
        crate::mods::is_trusted(name).then(|| crate::privileged::declared(true, &crate::mods::capabilities_with_why_in(&crate::mods::builtin_dir().join(name))))
    };

    type CFTypeRef = *const std::ffi::c_void;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        static kSecGuestAttributeAudit: CFTypeRef;
        static kSecCodeInfoCertificates: CFTypeRef;
        static kSecCodeInfoIdentifier: CFTypeRef;
        static kSecCodeInfoFlags: CFTypeRef;
        fn SecCodeCopySelf(flags: u32, code: *mut CFTypeRef) -> i32;
        fn SecCodeCopyGuestWithAttributes(host: CFTypeRef, attrs: CFTypeRef, flags: u32, guest: *mut CFTypeRef) -> i32;
        fn SecCodeCheckValidity(code: CFTypeRef, flags: u32, requirement: CFTypeRef) -> i32;
        fn SecCodeCopyPath(code: CFTypeRef, flags: u32, path: *mut CFTypeRef) -> i32;
        fn SecCodeCopySigningInformation(code: CFTypeRef, flags: u32, info: *mut CFTypeRef) -> i32;
        fn SecCertificateCopyData(cert: CFTypeRef) -> CFTypeRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        fn CFRelease(cf: CFTypeRef);
        fn CFDataCreate(alloc: CFTypeRef, bytes: *const u8, len: isize) -> CFTypeRef;
        fn CFDataGetLength(data: CFTypeRef) -> isize;
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFDictionaryCreate(alloc: CFTypeRef, keys: *const CFTypeRef, values: *const CFTypeRef, n: isize, kcb: *const u8, vcb: *const u8) -> CFTypeRef;
        fn CFDictionaryGetValue(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn CFArrayGetCount(array: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, i: isize) -> CFTypeRef;
        fn CFURLGetFileSystemRepresentation(url: CFTypeRef, resolve: u8, buf: *mut u8, len: isize) -> u8;
        fn CFNumberGetValue(n: CFTypeRef, kind: isize, out: *mut std::ffi::c_void) -> u8;
        fn CFStringGetCString(s: CFTypeRef, buf: *mut u8, len: isize, encoding: u32) -> u8;
    }

    /// Released when dropped.
    struct Cf(CFTypeRef);
    impl Drop for Cf {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }

    const SIGNING_INFORMATION: u32 = 1 << 1;

    fn bytes(data: CFTypeRef) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(CFDataGetBytePtr(data), CFDataGetLength(data) as usize).to_vec() }
    }

    /// kSecCodeSignatureRuntime: signed with the hardened runtime.
    const RUNTIME: u32 = 0x10000;

    /// A code's signing identifier, leaf certificate and whether it has
    /// the hardened runtime (Err: unsigned or ad hoc).
    fn signer(code: CFTypeRef) -> Result<(String, Vec<u8>, bool), String> {
        let mut info: CFTypeRef = std::ptr::null();
        if unsafe { SecCodeCopySigningInformation(code, SIGNING_INFORMATION, &mut info) } != 0 {
            return Err("its signature can't be read".into());
        }
        let info = Cf(info);
        let certs = unsafe { CFDictionaryGetValue(info.0, kSecCodeInfoCertificates) };
        if certs.is_null() || unsafe { CFArrayGetCount(certs) } == 0 {
            return Err("it's not signed with a certificate".into());
        }
        let leaf = Cf(unsafe { SecCertificateCopyData(CFArrayGetValueAtIndex(certs, 0)) });
        let id = unsafe { CFDictionaryGetValue(info.0, kSecCodeInfoIdentifier) };
        let mut buf = [0u8; 512];
        if id.is_null() || unsafe { CFStringGetCString(id, buf.as_mut_ptr(), buf.len() as isize, 0x0800_0100) } == 0 {
            return Err("its signature has no identifier".into());
        }
        let id = std::ffi::CStr::from_bytes_until_nul(&buf).map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let flags = unsafe { CFDictionaryGetValue(info.0, kSecCodeInfoFlags) };
        let mut bits: u32 = 0;
        // kCFNumberSInt32Type
        let runtime = !flags.is_null() && unsafe { CFNumberGetValue(flags, 3, (&mut bits as *mut u32).cast()) } != 0 && bits & RUNTIME != 0;
        Ok((id, bytes(leaf.0), runtime))
    }

    /// Who's calling, as its signature says.
    pub struct Caller {
        pub path: std::path::PathBuf,
        pub id: String,
        /// Its pid, from the audit token.
        pub pid: i32,
        pub leaf: Vec<u8>,
        pub runtime: bool,
        /// This process's leaf certificate (Managr's).
        pub mine: Vec<u8>,
    }

    /// The peer's id as a tile (its helper's `dev.irrg.managr.tile.<id>`),
    /// when it is a tile helper Managr made: in Tiles/ or
    /// ~/Applications/Managr (a launchable mod's app), with a valid
    /// signature by Managr's own certificate.
    pub fn tile_of(stream: &UnixStream) -> Result<String, String> {
        let c = caller(stream)?;
        verdict(&c, &tile_dirs())
    }

    /// Where tiles' apps are, as real paths (those that exist).
    pub fn tile_dirs() -> Vec<std::path::PathBuf> {
        // Real folders only: a linked ~/Applications/Managr isn't one Managr makes apps in.
        [crate::mods::support().join("Tiles"), crate::launchable::dir()]
            .iter()
            .filter(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()))
            .filter_map(|d| d.canonicalize().ok())
            .collect()
    }

    /// The process on the other end of `stream`, with a valid signature.
    pub fn caller(stream: &UnixStream) -> Result<Caller, String> {
        // The peer's audit token (LOCAL_PEERTOKEN), not its pid, which
        // could be reused.
        let mut token = [0u32; 8];
        let mut len = std::mem::size_of_val(&token) as libc::socklen_t;
        if unsafe { libc::getsockopt(stream.as_raw_fd(), 0, 6, token.as_mut_ptr().cast(), &mut len) } != 0 {
            return Err("can't tell who's calling".into());
        }
        let raw = token;
        let token = Cf(unsafe { CFDataCreate(std::ptr::null(), token.as_ptr().cast(), len as isize) });
        let key = unsafe { kSecGuestAttributeAudit };
        let attrs = Cf(unsafe { CFDictionaryCreate(std::ptr::null(), &key, &token.0, 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks) });
        let mut guest: CFTypeRef = std::ptr::null();
        if unsafe { SecCodeCopyGuestWithAttributes(std::ptr::null(), attrs.0, 0, &mut guest) } != 0 {
            return Err("can't find the calling process's code".into());
        }
        let guest = Cf(guest);
        if unsafe { SecCodeCheckValidity(guest.0, 0, std::ptr::null()) } != 0 {
            return Err("the caller's signature isn't valid".into());
        }
        let mut url: CFTypeRef = std::ptr::null();
        if unsafe { SecCodeCopyPath(guest.0, 0, &mut url) } != 0 {
            return Err("can't find the caller's app".into());
        }
        let url = Cf(url);
        let mut buf = [0u8; 4096];
        if unsafe { CFURLGetFileSystemRepresentation(url.0, 1, buf.as_mut_ptr(), buf.len() as isize) } == 0 {
            return Err("can't find the caller's app".into());
        }
        let path = std::path::PathBuf::from(std::ffi::CStr::from_bytes_until_nul(&buf).map_err(|e| e.to_string())?.to_string_lossy().into_owned());
        let (id, leaf, runtime) = signer(guest.0).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut me: CFTypeRef = std::ptr::null();
        if unsafe { SecCodeCopySelf(0, &mut me) } != 0 {
            return Err("can't read Managr's own signature".into());
        }
        let me = Cf(me);
        let (_, mine, _) = signer(me.0).map_err(|e| format!("Managr: {e}"))?;
        // audit_token_t's sixth word is the pid.
        Ok(Caller { path, id, pid: raw[5] as i32, leaf, runtime, mine })
    }

    /// Signed like Managr (its certificate, the hardened runtime).
    fn signed_like_managr(c: &Caller) -> Result<(), String> {
        if c.leaf != c.mine {
            return Err(format!("{} isn't signed like Managr", c.path.display()));
        }
        if !c.runtime {
            return Err(format!("{} isn't signed with the hardened runtime", c.path.display()));
        }
        Ok(())
    }

    /// Whether an app at `canonical` can be Managr itself: an app, outside
    /// `not_in` (Application Support's folder, so no tile or mod helper,
    /// and your folder, ~/.config/managr, where nothing is Managr's).
    fn managrs_place(canonical: &std::path::Path, not_in: &[std::path::PathBuf]) -> bool {
        canonical.extension().is_some_and(|e| e == "app") && !not_in.iter().any(|d| canonical.starts_with(d))
    }

    /// The rule, apart from macOS, for `managr shot` and the like: Managr's
    /// own program (its identifier, an app outside the folders `not_in`:
    /// managrs_place), signed like Managr.
    pub(super) fn cli_verdict(c: &Caller, not_in: &[std::path::PathBuf]) -> Result<(), String> {
        if c.id != "dev.irrg.managr" {
            return Err(format!("{} isn't Managr ({})", c.path.display(), c.id));
        }
        let canonical = c.path.canonicalize().map_err(|e| e.to_string())?;
        if !managrs_place(&canonical, not_in) {
            return Err(format!("{} isn't Managr's app", c.path.display()));
        }
        signed_like_managr(c)
    }

    /// The rule, apart from macOS: an app right in one of `tiles` (real
    /// paths), signed like Managr, as a tile helper.
    pub(super) fn verdict(c: &Caller, tiles: &[std::path::PathBuf]) -> Result<String, String> {
        let canonical = c.path.canonicalize().map_err(|e| e.to_string())?;
        if !canonical.parent().is_some_and(|p| tiles.iter().any(|t| t == p)) || canonical.extension().is_none_or(|e| e != "app") {
            return Err(format!("{} isn't one of Managr's tiles", c.path.display()));
        }
        signed_like_managr(c)?;
        c.id.strip_prefix("dev.irrg.managr.tile.").filter(|t| !t.is_empty()).map(String::from).ok_or_else(|| format!("{} isn't a tile ({})", c.path.display(), c.id))
    }

    /// Who a mod's helper answers: the Managr that started it (pid
    /// `managr`, its identifier, an app outside the folders `not_in`:
    /// managrs_place) or the tile of the helper's mod `tile`, signed like
    /// Managr either way.
    pub(super) fn helper_verdict(c: &Caller, managr: i32, not_in: &[std::path::PathBuf], tiles: &[std::path::PathBuf], tile: &str) -> Result<(), String> {
        if c.id == "dev.irrg.managr" {
            // Another copy (an old build, one in Downloads) isn't this one.
            if c.pid != managr {
                return Err(format!("{} isn't the Managr that started this helper", c.path.display()));
            }
            let canonical = c.path.canonicalize().map_err(|e| e.to_string())?;
            if !managrs_place(&canonical, not_in) {
                return Err(format!("{} isn't Managr's app", c.path.display()));
            }
            return signed_like_managr(c);
        }
        match verdict(c, tiles)? {
            t if t == tile => Ok(()),
            t => Err(format!("the {t} tile isn't this helper's mod's")),
        }
    }
}

/// Ok when the process on the other end of `stream` is Managr's own
/// program (the `managr` command, run from Managr.app, signed like this
/// Managr): no other process, tile or mod helper. Its pid, when it is.
pub fn caller_is_managr(stream: &UnixStream) -> Result<i32, String> {
    let c = peer::caller(stream)?;
    let support = crate::mods::support().canonicalize().map_err(|e| e.to_string())?;
    peer::cli_verdict(&c, &not_managrs(support))?;
    Ok(c.pid)
}

/// Folders no app in is Managr itself: Application Support's (tiles and
/// mods' helpers), your folder, and ~/Applications/Managr (launchable
/// mods' apps).
fn not_managrs(support: PathBuf) -> Vec<PathBuf> {
    let apps = crate::launchable::dir();
    vec![support, crate::paths::config(), apps.canonicalize().unwrap_or(apps)]
}

/// Every mod helper app made so far: (its mod's id, its name).
pub fn helpers() -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir()) else { return Vec::new() };
    let mut out: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            (path.extension()? == "app").then_some(())?;
            let plist = std::fs::read_to_string(path.join("Contents/Info.plist")).ok()?;
            let id = plist.split("dev.irrg.managr.mod.").nth(1)?.split('<').next()?.to_string();
            Some((id, path.file_stem()?.to_string_lossy().into_owned()))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Moves the helper app named `app` (as helpers() lists it) to the
/// Trash, with its stamp. Its System Settings entries stay until removed.
pub fn trash_helper(app: &str) -> Result<(), String> {
    if !helpers().iter().any(|(_, a)| a == app) {
        return Err(format!("no helper app named {app:?}"));
    }
    let path = dir().join(format!("{app}.app"));
    crate::pin::trash(&path)?;
    let _ = std::fs::remove_file(path.with_extension("stamp"));
    Ok(())
}

/// The helper app made for mod `name` in `brokers` (a brokers folder), by
/// the bundle id in its Info.plist, if there is one.
pub fn helper_of(brokers: &std::path::Path, name: &str) -> Option<PathBuf> {
    let id = safe(name)?;
    let want = format!("<string>dev.irrg.managr.mod.{id}</string>");
    std::fs::read_dir(brokers).ok()?.flatten().map(|e| e.path()).find(|path| {
        path.extension().is_some_and(|e| e == "app")
            && std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
            && std::fs::read_to_string(path.join("Contents/Info.plist")).is_ok_and(|p| p.contains(&want))
    })
}

/// What mod `name`'s helper leaves in `brokers` besides its app: its
/// socket and its locks. None for a name no helper is made for.
pub fn notes_of(brokers: &std::path::Path, name: &str) -> Option<Vec<PathBuf>> {
    let id = safe(name)?;
    Some(["sock", "run.lock", "start.lock"].iter().map(|e| brokers.join(format!("{id}.{e}"))).collect())
}

/// Quits mod `name`'s helper if it's running (only one Managr made, in
/// `brokers/`).
pub fn quit_helper(name: &str) {
    if let Some(id) = safe(name) {
        let n = crate::pin::force_quit_in(&format!("dev.irrg.managr.mod.{id}"), &dir());
        if n > 0 {
            eprintln!("managr: quit {name}'s helper");
        }
    }
}

/// Asks a helper that's already running; None when it isn't (nothing is
/// started for it).
pub fn ask_running(id: &str, request: Value) -> Option<Value> {
    let stream = UnixStream::connect(socket(id)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut writer = stream.try_clone().ok()?;
    writeln!(writer, "{request}").ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    let answer: Value = serde_json::from_str(&line).ok()?;
    answer.get("ok").cloned()
}

/// Makes (or updates) the mod's helper app and starts it.
fn start(name: &str, id: &str) -> Result<(), String> {
    let managr = crate::pin::app_bundle().ok_or("cannot find Managr.app")?;
    // "Managr Calendar", never just "Calendar": macOS's prompts name it,
    // and a bare app name reads as Apple's own (or something posing as it).
    // The folder has the same name: macOS shows the folder's, not the
    // Info.plist's, when they differ.
    let title = format!("Managr {}", crate::mods::title(name).unwrap_or_else(|| name.to_string())).replace(['/', ':'], " ");
    // Not "Mods": the file system ignores case, and Application Support's
    // `mods/` was your mods folder until 0034 (the move may leave it).
    let app = crate::helper_app::helper_app("brokers", &title, &title, &format!("dev.irrg.managr.mod.{id}"), true, &managr)
        .ok_or_else(|| format!("cannot make {name}'s helper app"))?;
    let _ = std::fs::create_dir_all(dir());
    crate::helper_app::open(&["-g", "-n"], &app, &["--broker", id, &std::process::id().to_string()])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The helper: answers on its socket until the process that started it
/// is gone. One already answering: this one leaves.
pub fn run(id: &str, parent: i32) {
    // A connection to the window server, as any app has: ScreenCaptureKit
    // (window pictures) asserts on one and aborts without it. Made by
    // setting NSApplication up; it's never run (no windows, no Dock icon).
    unsafe {
        let _: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NSApplication), sharedApplication];
    }
    let path = socket(id);
    // One helper per mod: the one holding this lock (for its whole life).
    // A second leaves before touching the socket, so it can't later remove
    // the live one's.
    let Some(only) = crate::pin::lock_file(&dir().join(format!("{id}.run.lock")), false) else {
        return;
    };
    std::mem::forget(only);
    // Yours only, so the socket is never open to others.
    if let Err(e) = private_dir(&dir()) {
        eprintln!("managr: {id}'s helper cannot listen: {e}");
        return;
    }
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("managr: {id}'s helper cannot listen: {e}");
            return;
        }
    };
    // Yours only.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if unsafe { kill(parent, 0) } != 0 {
                std::process::exit(0);
            }
        }
    });
    for stream in listener.incoming().flatten() {
        let id = id.to_string();
        std::thread::spawn(move || serve(stream, &id, parent));
    }
}

/// Whether the helper for mod `id` answers this caller: Managr, or the
/// mod's tile.
fn helper_answers(stream: &UnixStream, id: &str, managr: i32) -> Result<(), String> {
    let c = peer::caller(stream)?;
    let support = crate::mods::support().canonicalize().map_err(|e| e.to_string())?;
    peer::helper_verdict(&c, managr, &not_managrs(support), &peer::tile_dirs(), &tile_id(id))
}

/// What the mod with id `id` declares, as its mod.json in your mods folder
/// says now (a built-in, or a mod that's gone, declares nothing here).
fn declared_by_yours(id: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(crate::mods::user_dir()) else { return Vec::new() };
    entries
        .flatten()
        .find(|e| safe(&e.file_name().to_string_lossy()).as_deref() == Some(id))
        .map(|e| crate::privileged::declared(false, &crate::mods::capabilities_with_why_in(&e.path())))
        .unwrap_or_default()
}

fn serve(stream: UnixStream, id: &str, managr: i32) {
    if let Err(e) = helper_answers(&stream, id, managr) {
        eprintln!("managr: {id}'s helper refused a call: {e}");
        return;
    }
    let Ok(mut writer) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        // Checked here too, whatever the caller checked.
        let checked = |r: &Value| crate::privileged::check(id, &declared_by_yours(id), r).and_then(|()| handle(r));
        let (answer, refused) = answer(&line, checked, has_permission);
        if writeln!(writer, "{answer}").is_err() {
            return;
        }
        if refused {
            std::process::exit(0);
        }
    }
}

/// Whether this helper has the permission an op needs (true for ops that
/// need none).
fn has_permission(op: &str) -> bool {
    match op {
        "windowImage" => crate::capture::allowed(),
        _ => true,
    }
}

/// The answer to one request line, and whether the helper should leave
/// after sending it.
fn answer(line: &str, handle: impl Fn(&Value) -> Result<Value, String>, allowed: impl Fn(&str) -> bool) -> (Value, bool) {
    match serde_json::from_str::<Value>(line) {
        Ok(request) => match handle(&request) {
            Ok(v) => (json!({ "ok": v }), false),
            Err(e) => {
                // Refused for want of a permission (Screen Recording for a
                // window picture): macOS
                // applies it only when an app starts, so this one leaves
                // and the next request starts one that has it.
                let refused = !allowed(request.get("op").and_then(|o| o.as_str()).unwrap_or_default());
                (json!({ "error": e }), refused)
            }
        },
        Err(e) => (json!({ "error": e.to_string() }), false),
    }
}

/// One request, done here (in the helper or Managr, with its permissions).
fn handle(r: &Value) -> Result<Value, String> {
    let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let n = |k: &str| r.get(k).and_then(|v| v.as_f64()).unwrap_or_default();
    match s("op").as_str() {
        "appleScript" => {
            let targets = crate::script_check::targets(&s("source")).unwrap_or_default();
            let bundles: Vec<String> = targets
                .into_iter()
                .filter_map(|t| match t {
                    crate::script_check::Target::Id(b) => Some(b),
                    crate::script_check::Target::Name(n) => crate::script_check::bundle_id(&n),
                })
                .collect();
            crate::permissions::note_automation(&bundles);
            crate::tabs::script_text(&s("source")).map(Value::from)
        }
        "tabs" => {
            let bundle = s("bundle");
            if !crate::tabs::is_browser(&bundle) {
                return Ok(Value::Null);
            }
            crate::permissions::note_automation(std::slice::from_ref(&bundle));
            let list = crate::tabs::list(&bundle)?;
            Ok(Value::Array(
                list.into_iter()
                    .map(|t| json!({"window": t.window, "index": t.index, "title": t.title, "url": t.url, "active": t.active}))
                    .collect(),
            ))
        }
        "focusTab" => {
            let tab = crate::tabs::Tab { window: n("window") as usize, index: n("index") as usize, title: String::new(), url: String::new(), active: false };
            crate::permissions::note_automation(&[s("bundle")]);
            crate::tabs::focus(&s("bundle"), &tab);
            Ok(Value::Null)
        }
        "events" => crate::calendar::events(n("from"), n("to")).map(|list| serde_json::to_value(list).unwrap_or_default()),
        "windowImage" => {
            // The picture as a file Managr reads and removes.
            let png = crate::capture::png(n("id") as u32, n("maxWidth"))?;
            let file = dir().join(format!("{}-{}.png", std::process::id(), n("id") as u32));
            std::fs::write(&file, &png).map_err(|e| e.to_string())?;
            Ok(Value::from(file.to_string_lossy().into_owned()))
        }
        // The Wi-Fi network's name, or null (needs Location; asked here
        // the first time).
        "wifiName" => Ok(crate::wifi::name().map_or(Value::Null, Value::from)),
        // The public IP: one request to Cloudflare (public_ip.rs). The
        // error says why without the address; the caller logs it.
        "publicIP" => {
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or_default();
            crate::public_ip::ask().map(|ip| crate::public_ip::answer(ip, at)).map_err(|e| format!("no public IP: {e}"))
        }
        // What macOS has decided for this helper (its own permissions).
        "permissions" => Ok(Value::Array(crate::permissions::decided())),
        // Preferences' Open Setup: only in Managr, only for Preferences
        // (its tile, checked by for_tile), at a step named plainly.
        "openSetup" => {
            if !in_managr() || s("mod") != crate::mods::PREFERENCES {
                return Err("only Preferences can open setup".into());
            }
            let step = r.get("step").and_then(|v| v.as_str()).filter(|v| crate::setup::STEPS.contains(v)).map(String::from);
            crate::mods::open_setup_later(step);
            Ok(Value::Null)
        }
        other => Err(format!("no such request: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_names_fit_for_files() {
        for bad in ["", "../x", "a/b", ".x"] {
            assert_eq!(safe(bad), None, "{bad:?}");
        }
        assert_eq!(safe("music").as_deref(), Some("music"));
        assert_eq!(safe("my_mod").as_deref(), Some("my-mod"));
    }

    #[test]
    fn requests_that_stay_off_macos() {
        assert!(handle(&json!({ "op": "nope" })).unwrap_err().contains("no such request"));
        assert_eq!(handle(&json!({ "op": "tabs", "bundle": "com.example.notabrowser" })), Ok(Value::Null));
    }

    #[test]
    fn tiles_only_ask_for_their_own_trusted_mod() {
        let declared = |name: &str| match name {
            "music" => Some(vec!["automation:com.apple.Music".to_string()]),
            "managr-preferences" => Some(vec![]),
            _ => None,
        };
        let play = json!({ "op": "appleScript", "mod": "music", "source": "tell application id \"com.apple.Music\" to play" });
        assert!(for_tile("music", &play, &declared).is_ok());
        // Another tile, no mod, or a mod that isn't trusted.
        assert!(for_tile("calendar", &play, &declared).is_err());
        assert!(for_tile("music", &json!({ "op": "appleScript" }), &declared).is_err());
        assert!(for_tile("mine", &json!({ "op": "permissions", "mod": "mine" }), &declared).is_err());
        assert!(for_tile("..-x", &json!({ "op": "permissions", "mod": "../x" }), &declared).is_err());
        // Undeclared: checked here, whatever the tile checked.
        assert!(for_tile("music", &json!({ "op": "events", "mod": "music" }), &declared).is_err());
        assert!(for_tile("music", &json!({ "op": "publicIP", "mod": "music" }), &declared).is_err());
        let wifi = |name: &str| (name == "wifi").then(|| vec!["network".to_string(), "publicIP".to_string()]);
        assert!(for_tile("wifi", &json!({ "op": "publicIP", "mod": "wifi" }), &wifi).is_ok());
    }

    #[test]
    fn only_managrs_tile_helpers_are_answered() {
        let tmp = std::env::temp_dir().join(format!("managr-peer-{}", std::process::id()));
        let tiles = tmp.join("Tiles");
        let app = tiles.join("music.app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(tmp.join("brokers/x.app")).unwrap();
        // A launchable mod's app, in ~/Applications/Managr.
        let apps = tmp.join("Applications/Managr");
        std::fs::create_dir_all(apps.join("Music.app")).unwrap();
        std::fs::create_dir_all(tmp.join("Applications/Other/Music.app")).unwrap();
        let tiles = vec![tiles.canonicalize().unwrap(), apps.canonicalize().unwrap()];
        let id = "dev.irrg.managr.tile.music";
        let c = |path: &std::path::Path, id: &str, leaf: &[u8], runtime: bool| peer::Caller { path: path.to_path_buf(), id: id.into(), pid: 1, leaf: leaf.to_vec(), runtime, mine: b"me".to_vec() };
        assert_eq!(peer::verdict(&c(&app, id, b"me", true), &tiles).as_deref(), Ok("music"));
        assert!(peer::verdict(&c(&app, id, b"other", true), &tiles).is_err());
        assert!(peer::verdict(&c(&app, id, b"me", false), &tiles).is_err());
        assert!(peer::verdict(&c(&app, "dev.irrg.managr.mod.music", b"me", true), &tiles).is_err());
        assert!(peer::verdict(&c(&tmp.join("brokers/x.app"), id, b"me", true), &tiles).is_err());
        assert!(peer::verdict(&c(&tiles[0].join("../Tiles/../brokers/x.app"), id, b"me", true), &tiles).is_err());
        assert_eq!(peer::verdict(&c(&apps.join("Music.app"), id, b"me", true), &tiles).as_deref(), Ok("music"));
        assert!(peer::verdict(&c(&apps.join("Music.app"), id, b"other", true), &tiles).is_err());
        assert!(peer::verdict(&c(&tmp.join("Applications/Other/Music.app"), id, b"me", true), &tiles).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn helpers_answer_managr_and_their_mods_tile() {
        let tmp = std::env::temp_dir().join(format!("managr-helper-peer-{}", std::process::id()));
        let support = tmp.join("Support");
        let tiles = support.join("Tiles");
        for d in ["Support/Tiles/music.app", "Support/Tiles/calendar.app", "Support/brokers/x.app", "Applications/Managr.app", "config/mods/x/Managr.app"] {
            std::fs::create_dir_all(tmp.join(d)).unwrap();
        }
        let (support, tiles) = (support.canonicalize().unwrap(), tiles.canonicalize().unwrap());
        let c = |path: std::path::PathBuf, id: &str, leaf: &[u8], runtime: bool| peer::Caller { path, id: id.into(), pid: 1, leaf: leaf.to_vec(), runtime, mine: b"me".to_vec() };
        let managr = tmp.join("Applications/Managr.app");
        let config = tmp.join("config").canonicalize().unwrap();
        let tiles = vec![tiles];
        let ok = |x: peer::Caller| peer::helper_verdict(&x, 1, &[support.clone(), config.clone()], &tiles, "music").is_ok();
        assert!(ok(c(managr.clone(), "dev.irrg.managr", b"me", true)));
        assert!(!ok(c(managr.clone(), "dev.irrg.managr", b"other", true)));
        assert!(!ok(c(managr.clone(), "dev.irrg.managr", b"me", false)));
        assert!(!ok(c(managr.clone(), "com.example.other", b"me", true)));
        // Signed like Managr but not the process that started the helper.
        assert!(!ok(peer::Caller { pid: 2, ..c(managr, "dev.irrg.managr", b"me", true) }));
        // Managr's identifier on a helper in Application Support: not Managr.
        assert!(!ok(c(support.join("brokers/x.app"), "dev.irrg.managr", b"me", true)));
        // Nor a copy in your folder (~/.config/managr).
        assert!(!ok(c(config.join("mods/x/Managr.app"), "dev.irrg.managr", b"me", true)));
        assert!(ok(c(tiles[0].join("music.app"), "dev.irrg.managr.tile.music", b"me", true)));
        assert!(!ok(c(tiles[0].join("calendar.app"), "dev.irrg.managr.tile.calendar", b"me", true)));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn only_managrs_own_program_may_ask_for_a_shot() {
        let tmp = std::env::temp_dir().join(format!("managr-cli-peer-{}", std::process::id()));
        for d in ["Support/Tiles/music.app", "Support/brokers/x.app", "Applications/Managr.app", "Applications/Managr/Managr.app", "bin", "config/Managr.app"] {
            std::fs::create_dir_all(tmp.join(d)).unwrap();
        }
        let support = [tmp.join("Support").canonicalize().unwrap(), tmp.join("config").canonicalize().unwrap(), tmp.join("Applications/Managr").canonicalize().unwrap()];
        let c = |path: std::path::PathBuf, id: &str, leaf: &[u8], runtime: bool| peer::Caller { path, id: id.into(), pid: 7, leaf: leaf.to_vec(), runtime, mine: b"me".to_vec() };
        let managr = tmp.join("Applications/Managr.app");
        assert!(peer::cli_verdict(&c(managr.clone(), "dev.irrg.managr", b"me", true), &support).is_ok());
        assert!(peer::cli_verdict(&c(managr.clone(), "dev.irrg.managr", b"other", true), &support).is_err());
        assert!(peer::cli_verdict(&c(managr.clone(), "dev.irrg.managr", b"me", false), &support).is_err());
        assert!(peer::cli_verdict(&c(managr, "com.example.other", b"me", true), &support).is_err());
        // A tile or a mod's helper, even with Managr's identifier: no.
        assert!(peer::cli_verdict(&c(support[0].join("Tiles/music.app"), "dev.irrg.managr.tile.music", b"me", true), &support).is_err());
        assert!(peer::cli_verdict(&c(support[0].join("brokers/x.app"), "dev.irrg.managr", b"me", true), &support).is_err());
        // An app in ~/Applications/Managr, where launchable mods' apps are.
        assert!(peer::cli_verdict(&c(tmp.join("Applications/Managr/Managr.app"), "dev.irrg.managr", b"me", true), &support).is_err());
        // A loose program, not an app.
        assert!(peer::cli_verdict(&c(tmp.join("bin"), "dev.irrg.managr", b"me", true), &support).is_err());
        // A copy of Managr in your folder (~/.config/managr): no.
        assert!(peer::cli_verdict(&c(tmp.join("config/Managr.app"), "dev.irrg.managr", b"me", true), &support).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn private_dirs_are_checked() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = std::env::temp_dir().join(format!("managr-private-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(private_dir(&tmp).is_ok());
        assert_eq!(std::fs::metadata(&tmp).unwrap().permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn answers_to_lines() {
        let fail = |_: &Value| -> Result<Value, String> { Err("no".into()) };
        let ok = |_: &Value| -> Result<Value, String> { Ok(json!(1)) };
        let lacks = |op: &str| op != "windowImage";
        let (a, exit) = answer("not json", ok, |_| true);
        assert!(a["error"].is_string() && !exit);
        assert_eq!(answer("{}", ok, |_| true), (json!({ "ok": 1 }), false));
        assert_eq!(answer(r#"{"op":"tabs"}"#, fail, lacks), (json!({ "error": "no" }), false));
        // Refused for want of a permission: the helper leaves.
        assert_eq!(answer(r#"{"op":"windowImage"}"#, fail, lacks), (json!({ "error": "no" }), true));
        assert!(!answer(r#"{"op":"windowImage"}"#, fail, |_| true).1);
        // A permission's lack doesn't matter when the op worked.
        assert!(!answer(r#"{"op":"windowImage"}"#, ok, lacks).1);
    }
}
