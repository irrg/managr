//! Network facts no macOS permission guards: an interface's IPv4 address
//! (getifaddrs), the default route and its router (the routing table,
//! through sysctl), and traffic rates from the interface's byte counters.
//! Nothing here shells out or contacts another machine, so there's no
//! public address: finding it would mean asking a server outside.

use std::ffi::{CStr, CString, c_int, c_void};
use std::mem::{offset_of, size_of};
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A default route: the interface it leaves by (its index), the router it
/// goes through, and whether it's scoped to that interface (macOS keeps
/// one per interface besides the primary one).
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultRoute {
    pub index: u32,
    pub router: Ipv4Addr,
    pub scoped: bool,
}

/// A sysctl's whole answer. The routing table can grow between asking its
/// size and reading it: a little room, and a few tries.
fn sysctl(mib: &mut [c_int]) -> Option<Vec<u8>> {
    for _ in 0..3 {
        let mut len = 0usize;
        // SAFETY: a size query, no buffer.
        if unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as u32, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) } != 0 {
            return None;
        }
        let mut buf = vec![0u8; len + len / 8 + 512];
        let mut len = buf.len();
        // SAFETY: `buf` holds `len` bytes.
        let ok = unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as u32, buf.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut(), 0) };
        if ok == 0 {
            buf.truncate(len);
            return Some(buf);
        }
        if std::io::Error::last_os_error().raw_os_error() != Some(libc::ENOMEM) {
            return None;
        }
    }
    None
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_ne_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn i32_at(b: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_ne_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_ne_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The routing socket's messages in a dump, each its own bytes (its first
/// two bytes are its length).
fn messages(buf: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let len = u16_at(buf, at)? as usize;
        if len < 4 || at + len > buf.len() {
            return None;
        }
        let msg = &buf[at..at + len];
        at += len;
        Some(msg)
    })
}

/// A socket address's room after a routing message: its length rounded up
/// to 4 bytes, or 4 for an empty one (Darwin's ROUNDUP).
fn padded(len: usize) -> usize {
    if len == 0 { 4 } else { (len + 3) & !3 }
}

/// The addresses after a route message's header, by slot (RTAX_DST,
/// RTAX_GATEWAY, RTAX_NETMASK, …), for the bits set in `addrs`.
fn addresses(mut rest: &[u8], addrs: i32) -> [Option<&[u8]>; 8] {
    let mut out = [None; 8];
    for (slot, found) in out.iter_mut().enumerate() {
        if addrs & (1 << slot) == 0 {
            continue;
        }
        let Some(&len) = rest.first() else { break };
        let len = len as usize;
        *found = Some(&rest[..len.min(rest.len())]);
        rest = &rest[padded(len).min(rest.len())..];
    }
    out
}

/// An IPv4 socket address's address, or None for another kind.
fn ipv4(sa: &[u8]) -> Option<Ipv4Addr> {
    if sa.len() < 8 || sa[1] as c_int != libc::AF_INET {
        return None;
    }
    Some(Ipv4Addr::new(sa[4], sa[5], sa[6], sa[7]))
}

/// The default routes in a dump of the routing table (NET_RT_FLAGS for
/// RTF_GATEWAY): destination 0.0.0.0 with no mask, through an IPv4 router.
pub fn default_routes(buf: &[u8]) -> Vec<DefaultRoute> {
    let header = size_of::<libc::rt_msghdr>();
    let mut out = Vec::new();
    for msg in messages(buf) {
        if msg.len() < header {
            continue;
        }
        let (Some(flags), Some(addrs), Some(index)) = (
            i32_at(msg, offset_of!(libc::rt_msghdr, rtm_flags)),
            i32_at(msg, offset_of!(libc::rt_msghdr, rtm_addrs)),
            u16_at(msg, offset_of!(libc::rt_msghdr, rtm_index)),
        ) else {
            continue;
        };
        if flags & libc::RTF_GATEWAY == 0 {
            continue;
        }
        let slots = addresses(&msg[header..], addrs);
        let default = slots[libc::RTAX_DST as usize].and_then(ipv4) == Some(Ipv4Addr::UNSPECIFIED);
        // No mask, or one of zeros (an empty or cut-short address).
        let no_mask = slots[libc::RTAX_NETMASK as usize].is_none_or(|m| m.iter().skip(4).all(|b| *b == 0));
        let Some(router) = slots[libc::RTAX_GATEWAY as usize].and_then(ipv4) else { continue };
        if default && no_mask {
            out.push(DefaultRoute { index: index as u32, router, scoped: flags & libc::RTF_IFSCOPE != 0 });
        }
    }
    out
}

/// The default routes now.
pub fn routes() -> Vec<DefaultRoute> {
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, libc::AF_INET, libc::NET_RT_FLAGS, libc::RTF_GATEWAY];
    sysctl(&mut mib).map(|b| default_routes(&b)).unwrap_or_default()
}

/// The interface traffic leaves by: the unscoped default route's, else
/// the first default route's.
pub fn primary(routes: &[DefaultRoute]) -> Option<u32> {
    routes.iter().find(|r| !r.scoped).or(routes.first()).map(|r| r.index)
}

/// The router for an interface (by index), from the default routes.
pub fn router_of(routes: &[DefaultRoute], index: u32) -> Option<Ipv4Addr> {
    routes.iter().find(|r| r.index == index).map(|r| r.router)
}

/// An interface's index by name ("en0"), or None.
pub fn index_of(name: &str) -> Option<u32> {
    let name = CString::new(name).ok()?;
    // SAFETY: a NUL-terminated name.
    let i = unsafe { libc::if_nametoindex(name.as_ptr()) };
    (i != 0).then_some(i)
}

/// An interface's name by index, or None.
pub fn name_of(index: u32) -> Option<String> {
    let mut buf = [0 as libc::c_char; libc::IF_NAMESIZE];
    // SAFETY: `buf` holds IF_NAMESIZE bytes, as if_indextoname wants.
    let p = unsafe { libc::if_indextoname(index, buf.as_mut_ptr()) };
    if p.is_null() {
        return None;
    }
    // SAFETY: filled with a NUL-terminated name.
    Some(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
}

/// An interface's IPv4 address, or None.
pub fn ipv4_of(name: &str) -> Option<Ipv4Addr> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list`, freed below.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return None;
    }
    let mut found = None;
    let mut at = list;
    while !at.is_null() {
        // SAFETY: a node of the list getifaddrs made.
        let ifa = unsafe { &*at };
        at = ifa.ifa_next;
        if ifa.ifa_addr.is_null() || ifa.ifa_name.is_null() {
            continue;
        }
        // SAFETY: both checked non-null above.
        let (family, here) = unsafe { ((*ifa.ifa_addr).sa_family as c_int, CStr::from_ptr(ifa.ifa_name)) };
        if family != libc::AF_INET || here.to_bytes() != name.as_bytes() {
            continue;
        }
        // SAFETY: an AF_INET address is a sockaddr_in.
        let sin = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
        found = Some(Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)));
        break;
    }
    // SAFETY: the list from getifaddrs, freed once.
    unsafe { libc::freeifaddrs(list) };
    found
}

/// An interface's byte counters (received, sent) in a dump of the
/// interface list (NET_RT_IFLIST2: 64-bit counters).
pub fn counters(buf: &[u8], index: u32) -> Option<(u64, u64)> {
    let data = offset_of!(libc::if_msghdr2, ifm_data);
    for msg in messages(buf) {
        if msg[3] as c_int != libc::RTM_IFINFO2 || msg.len() < size_of::<libc::if_msghdr2>() {
            continue;
        }
        if u16_at(msg, offset_of!(libc::if_msghdr2, ifm_index))? as u32 != index {
            continue;
        }
        let down = u64_at(msg, data + offset_of!(libc::if_data64, ifi_ibytes))?;
        let up = u64_at(msg, data + offset_of!(libc::if_data64, ifi_obytes))?;
        return Some((down, up));
    }
    None
}

/// A reading of an interface's counters.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub at: Instant,
    pub index: u32,
    pub down: u64,
    pub up: u64,
}

/// The rates last worked out, and the reading they ended on.
#[derive(Debug, Clone, Copy)]
pub struct Last {
    pub sample: Sample,
    /// (up, down) in bytes a second; None on the first reading.
    pub rates: Option<(f64, f64)>,
}

/// Readings closer than this reuse the last rates: two mods polling at
/// once would otherwise each see a sliver of time.
pub const MIN_GAP: Duration = Duration::from_millis(500);

/// Bytes a second (up, down) between two readings of the same interface;
/// None when the interface changed or a counter went back (it was reset).
pub fn between(prev: &Sample, now: &Sample) -> Option<(f64, f64)> {
    if prev.index != now.index {
        return None;
    }
    let dt = now.at.checked_duration_since(prev.at)?.as_secs_f64();
    if dt <= 0.0 {
        return None;
    }
    Some((now.up.checked_sub(prev.up)? as f64 / dt, now.down.checked_sub(prev.down)? as f64 / dt))
}

/// Takes a reading: the rates since the last one (kept in `last`), or the
/// last rates again when it was under MIN_GAP ago.
pub fn step(last: &mut Option<Last>, now: Sample) -> Option<(f64, f64)> {
    if let Some(l) = last
        && l.sample.index == now.index
        && now.at.saturating_duration_since(l.sample.at) < MIN_GAP
    {
        return l.rates;
    }
    let rates = last.as_ref().and_then(|l| between(&l.sample, &now));
    *last = Some(Last { sample: now, rates });
    rates
}

/// Traffic on the primary interface: (interface, up, down), bytes a
/// second since the reading kept in `last` (each caller keeps its own, so
/// two callers never split one interval); the rates are None on a
/// caller's first call, and right after the interface changes. None
/// without a default route.
pub fn rates(last: &Mutex<Option<Last>>) -> Option<(String, Option<(f64, f64)>)> {
    let index = primary(&routes())?;
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
    let (down, up) = counters(&sysctl(&mut mib)?, index)?;
    let rates = step(&mut last.lock().unwrap_or_else(|e| e.into_inner()), Sample { at: Instant::now(), index, down, up });
    Some((name_of(index).unwrap_or_default(), rates))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A route message: header with `flags`, `index` and the addresses
    /// given (slot, bytes), each padded as the kernel does.
    fn route(index: u16, flags: i32, addrs: &[(usize, Vec<u8>)]) -> Vec<u8> {
        let header = size_of::<libc::rt_msghdr>();
        let mut msg = vec![0u8; header];
        let mut bits: i32 = 0;
        for (slot, sa) in addrs {
            bits |= 1 << slot;
            let mut sa = sa.clone();
            sa.resize(padded(sa.len()), 0);
            msg.extend(sa);
        }
        let len = msg.len() as u16;
        msg[0..2].copy_from_slice(&len.to_ne_bytes());
        msg[2] = libc::RTM_VERSION as u8;
        msg[3] = libc::RTM_GET as u8;
        msg[offset_of!(libc::rt_msghdr, rtm_index)..][..2].copy_from_slice(&index.to_ne_bytes());
        msg[offset_of!(libc::rt_msghdr, rtm_flags)..][..4].copy_from_slice(&flags.to_ne_bytes());
        msg[offset_of!(libc::rt_msghdr, rtm_addrs)..][..4].copy_from_slice(&bits.to_ne_bytes());
        msg
    }

    fn sin(a: [u8; 4]) -> Vec<u8> {
        let mut sa = vec![16u8, libc::AF_INET as u8, 0, 0];
        sa.extend(a);
        sa.extend([0u8; 8]);
        sa
    }

    const DST: usize = libc::RTAX_DST as usize;
    const GW: usize = libc::RTAX_GATEWAY as usize;
    const MASK: usize = libc::RTAX_NETMASK as usize;

    #[test]
    fn default_routes_are_found_in_a_dump() {
        let gw = libc::RTF_GATEWAY | libc::RTF_UP;
        let mut dump = Vec::new();
        // The primary default route, through 192.168.1.1 on index 14; its
        // mask is an empty address (length 0).
        dump.extend(route(14, gw, &[(DST, sin([0, 0, 0, 0])), (GW, sin([192, 168, 1, 1])), (MASK, vec![0])]));
        // A route to 10/8: not a default.
        dump.extend(route(14, gw, &[(DST, sin([10, 0, 0, 0])), (GW, sin([192, 168, 1, 1])), (MASK, vec![5, 0xff, 0, 0, 0xff])]));
        // A scoped default on index 20, without a mask.
        dump.extend(route(20, gw | libc::RTF_IFSCOPE, &[(DST, sin([0, 0, 0, 0])), (GW, sin([10, 8, 0, 1]))]));
        // A default through a link address (no router): left out.
        dump.extend(route(21, gw, &[(DST, sin([0, 0, 0, 0])), (GW, vec![20, libc::AF_LINK as u8, 21, 0])]));
        let found = default_routes(&dump);
        assert_eq!(
            found,
            vec![
                DefaultRoute { index: 14, router: Ipv4Addr::new(192, 168, 1, 1), scoped: false },
                DefaultRoute { index: 20, router: Ipv4Addr::new(10, 8, 0, 1), scoped: true },
            ]
        );
        assert_eq!(primary(&found), Some(14));
        assert_eq!(router_of(&found, 20), Some(Ipv4Addr::new(10, 8, 0, 1)));
        assert_eq!(router_of(&found, 3), None);
        // Only scoped ones: the first.
        assert_eq!(primary(&found[1..]), Some(20));
        assert_eq!(primary(&[]), None);
    }

    #[test]
    fn a_cut_short_dump_stops_cleanly() {
        let mut dump = route(14, libc::RTF_GATEWAY, &[(DST, sin([0, 0, 0, 0])), (GW, sin([192, 168, 1, 1]))]);
        dump.truncate(dump.len() - 3);
        assert!(default_routes(&dump).is_empty());
        assert!(default_routes(&[]).is_empty());
        assert!(default_routes(&[0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn counters_come_from_the_interface_list() {
        let size = size_of::<libc::if_msghdr2>();
        let one = |index: u16, down: u64, up: u64| {
            let mut m = vec![0u8; size];
            m[0..2].copy_from_slice(&(size as u16).to_ne_bytes());
            m[3] = libc::RTM_IFINFO2 as u8;
            m[offset_of!(libc::if_msghdr2, ifm_index)..][..2].copy_from_slice(&index.to_ne_bytes());
            let data = offset_of!(libc::if_msghdr2, ifm_data);
            m[data + offset_of!(libc::if_data64, ifi_ibytes)..][..8].copy_from_slice(&down.to_ne_bytes());
            m[data + offset_of!(libc::if_data64, ifi_obytes)..][..8].copy_from_slice(&up.to_ne_bytes());
            m
        };
        let mut dump = one(1, 5, 6);
        // An address message between: skipped by its length.
        dump.extend([8, 0, 5, 0x13, 0, 0, 0, 0]);
        dump.extend(one(14, 1 << 40, 777));
        assert_eq!(counters(&dump, 14), Some((1 << 40, 777)));
        assert_eq!(counters(&dump, 1), Some((5, 6)));
        assert_eq!(counters(&dump, 2), None);
    }

    #[test]
    fn rates_are_bytes_a_second_between_readings() {
        let t = Instant::now();
        let s = |ms: u64, index: u32, down: u64, up: u64| Sample { at: t + Duration::from_millis(ms), index, down, up };
        assert_eq!(between(&s(0, 1, 1000, 100), &s(2000, 1, 5000, 300)), Some((100.0, 2000.0)));
        // Another interface, a reset counter, or time going back: none.
        assert_eq!(between(&s(0, 1, 0, 0), &s(1000, 2, 10, 10)), None);
        assert_eq!(between(&s(0, 1, 500, 0), &s(1000, 1, 10, 10)), None);
        assert_eq!(between(&s(1000, 1, 0, 0), &s(0, 1, 10, 10)), None);

        let mut last = None;
        // The first reading has nothing to compare with.
        assert_eq!(step(&mut last, s(0, 1, 0, 0)), None);
        assert_eq!(step(&mut last, s(1000, 1, 1000, 10)), Some((10.0, 1000.0)));
        // Too soon after: the same rates, and the reading isn't kept.
        assert_eq!(step(&mut last, s(1100, 1, 9000, 9000)), Some((10.0, 1000.0)));
        assert_eq!(last.unwrap().sample.down, 1000);
        // Another interface, however soon: starts over.
        assert_eq!(step(&mut last, s(1200, 2, 0, 0)), None);
        assert_eq!(step(&mut last, s(2200, 2, 500, 50)), Some((50.0, 500.0)));

        // Two callers, each with its own reading: one calling between the
        // other's calls doesn't shorten the other's interval.
        let (mut a, mut b) = (None, None);
        step(&mut a, s(0, 1, 0, 0));
        step(&mut b, s(1000, 1, 1000, 1000));
        assert_eq!(step(&mut a, s(2000, 1, 2000, 2000)), Some((1000.0, 1000.0)));
        assert_eq!(step(&mut b, s(3000, 1, 3000, 3000)), Some((1000.0, 1000.0)));
    }

    #[test]
    fn padding_follows_darwin() {
        assert_eq!(padded(0), 4);
        assert_eq!(padded(1), 4);
        assert_eq!(padded(16), 16);
        assert_eq!(padded(17), 20);
    }

    /// The real table and counters answer, without failing (values vary).
    #[test]
    fn the_live_readers_run() {
        let routes = routes();
        if let Some(i) = primary(&routes) {
            assert!(name_of(i).is_some());
            // The interface list has the primary interface: what a struct
            // layout mismatch would break.
            let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
            let (down, _) = counters(&sysctl(&mut mib).unwrap(), i).expect("the primary interface's counters");
            assert!(down > 0);
            assert!(rates(&Mutex::new(None)).is_some());
        }
        assert_eq!(ipv4_of("lo0"), Some(Ipv4Addr::LOCALHOST));
        assert_eq!(index_of("no-such-interface"), None);
    }
}
