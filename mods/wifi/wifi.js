// Pure helpers for the Wi-Fi mod: no imports, so Node can test them.

// The refresh setting in milliseconds, checked: settings.json is hand-edited.
export function interval(seconds) {
  const s = Number(seconds);
  return (Number.isFinite(s) && s >= 1 ? Math.min(s, 60) : 2) * 1000;
}

// Whether it's time for the next read. The timer ticks each second and
// ticks drift by a few milliseconds, so a read due "now" counts: without
// the slack, a 2 s refresh would often wait 3 s.
export function due(now, last, ms) {
  return now - last >= ms - 250;
}

// A plain word for signal quality, from RSSI in dBm.
export function quality(rssi) {
  if (typeof rssi !== "number" || !Number.isFinite(rssi)) return null;
  if (rssi >= -55) return "Excellent";
  if (rssi >= -67) return "Good";
  if (rssi >= -75) return "Fair";
  return "Poor";
}

// The Lucide icon for the rail: bars by quality, off when not joined.
export function icon(info) {
  if (!info) return "wifi-off";
  return { Excellent: "wifi", Good: "wifi-high", Fair: "wifi-low", Poor: "wifi-zero" }[quality(info.rssi)] ?? "wifi-zero";
}

// Bytes a second as text, in powers of 1000 as macOS shows them.
export function rate(bytes) {
  if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes < 0) return "–";
  const units = ["B/s", "KB/s", "MB/s", "GB/s"];
  let v = bytes;
  let i = 0;
  // Rounding decides the unit, so 999.7 KB/s reads "1.0 MB/s", not "1000 KB/s".
  while (v >= 999.5 && i < units.length - 1) {
    v /= 1000;
    i += 1;
  }
  return `${i === 0 || v >= 99.95 ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
}

export function band(b) {
  return b ? `${b} GHz` : "–";
}

export function speed(mbps) {
  return typeof mbps === "number" && Number.isFinite(mbps) ? `${Math.round(mbps)} Mbps` : "–";
}

// With a true minus sign, as the design writes it ("−55 dBm").
export function dbm(v) {
  return typeof v === "number" && Number.isFinite(v) ? `${String(Math.round(v)).replace("-", "−")} dBm` : "–";
}

// What a copy opening late (a card) starts from: the history another copy
// of this mod shared (the rail item keeps one), and its rates while fresh
// (within 1.5 refreshes), until this copy has its own. A value that isn't
// one of ours (any mod can share under the key), or is dated in the
// future, gives nothing.
export function seed(theirs, now, ms) {
  const none = { history: [], rates: null };
  if (!theirs || typeof theirs !== "object" || !Array.isArray(theirs.history)) return none;
  if (typeof theirs.at !== "number" || theirs.at > now) return none;
  const r = theirs.rates;
  const fresh = now - theirs.at < ms * 1.5 && r && typeof r.up === "number" && typeof r.down === "number";
  return { history: push(theirs.history, { at: now, up: null, down: null }, now), rates: fresh ? r : null };
}

// Whether a read should also ask wifiName(): only where the name shows
// (not the rail item, so the Location prompt never comes at launch), only
// while wifiInfo() has no name (a tile, or Location not yet allowed), and
// then once per link, or each 30 s to notice a grant.
export function askName(place, info, asked, now) {
  if (place === "rail" || !info || info.ssid) return false;
  if (!asked) return true;
  return asked.link !== linkOf(info) || now - asked.at >= 30_000;
}

// What identifies the joined network well enough to re-ask its name.
export function linkOf(info) {
  return info ? `${info.interface}|${info.channel}|${info.router}|${info.ip}` : "";
}

// How long the sparkline looks back.
export const WINDOW_MS = 60_000;

// The charts' bars (docs/design/2026-12-23/components.md §8): 2 apart and up
// to 28 high (30 of them at the standard 2 s refresh, one per sample), zero
// a 2-high mark. The design gives these numbers and no token has them.
export const CHART = { gap: 2, height: 28, zero: 2 };

// Where the card puts its sections in two columns, in a window that wide
// (components.md §4).
export const TWO_COLUMNS = 560;

// Whether a window this wide shows two columns.
export function columns(width) {
  return typeof width === "number" && width >= TWO_COLUMNS;
}

// How the card lays out where it is: in a popover, a card ("card"); in a
// tile while it opens (height 0, measured), one column a card wide
// ("opening"); once open, filling the window, one column ("column") or,
// from TWO_COLUMNS wide, two ("columns"). In two columns the left column
// (details and addresses) sets the height: the charts column takes exactly
// that, each chart half, so it never makes the window taller.
export function layout(place, width, height) {
  if (place !== "tile") return "card";
  if (!(height > 0)) return "opening";
  return columns(width) ? "columns" : "column";
}

// How many bars the window holds at a refresh interval: one per sample,
// 30 at 2 s, at least one.
export function slots(ms) {
  return Math.max(1, Math.round(WINDOW_MS / ms));
}

// Adds a sample ({ at, up, down }) and drops what's older than the window.
// Samples with no rates (the first call, an interface change) are skipped.
// Kept to a minute at the fastest refresh (1 s).
export function push(history, sample, now = sample.at) {
  const kept = (Array.isArray(history) ? history : []).filter((s) => s && typeof s.at === "number" && now - s.at < WINDOW_MS);
  if (typeof sample.up === "number" && typeof sample.down === "number") kept.push(sample);
  return kept.slice(-slots(1000));
}

// Bar heights for one direction, one bar per slot across the window: the
// latest samples at the right, and null for slots no sample has reached
// yet (drawn as an empty track). Heights run 0..max, scaled to the
// window's busiest sample; a sample above 0 is at least 1.
export function bars(history, key, max, count) {
  const recent = (Array.isArray(history) ? history : []).slice(-count);
  const values = recent.map((s) => Math.max(0, Number(s?.[key]) || 0));
  const top = Math.max(1, ...values);
  const heights = values.map((v) => (v === 0 ? 0 : Math.max(1, Math.round((v / top) * max))));
  return [...Array(count - heights.length).fill(null), ...heights];
}

// The public IP row: hidden until asked, one request per click, shown
// until hidden or the network changes, never saved. States: { state:
// "hidden" | "asking" | "shown" | "failed", ip?, family?, net?, n }; `n`
// counts asks, so an answer to an ask since hidden or replaced is dropped.
export const PUBLIC_HIDDEN = { state: "hidden", n: 0 };

// What the network is, for clearing the address when it changes: its
// name, router and local IP. A name that's unknown on one side (Location
// not allowed yet, or allowed since) doesn't count as a change.
export function netOf(info, name) {
  return info ? { name: name ?? null, router: info.router ?? null, ip: info.ip ?? null } : null;
}

export function sameNet(a, b) {
  if (!a || !b) return false;
  if (a.router !== b.router || a.ip !== b.ip) return false;
  return a.name === null || b.name === null || a.name === b.name;
}

// A click on Show or Try Again: a new ask, unless one is in flight.
export function askPublic(p, net) {
  if (p.state === "asking") return p;
  return { state: "asking", net, n: p.n + 1 };
}

// The answer to ask `n`: shown when it's an address, failed otherwise.
// Dropped when it isn't the ask in flight.
export function gotPublic(p, n, answer) {
  if (p.state !== "asking" || p.n !== n) return p;
  const ok = answer && typeof answer.ip === "string" && answer.ip.length > 0 && answer.ip.length <= 45;
  return ok ? { state: "shown", ip: answer.ip, family: answer.family ?? null, net: p.net, n } : { state: "failed", net: p.net, n };
}

// Hide: forgets the address, and drops an answer still coming.
export function hidePublic(p) {
  return { state: "hidden", n: p.n + 1 };
}

// A fresh read of the network: anything but hidden clears when it's a
// different network (or none).
export function onNet(p, net) {
  if (p.state === "hidden" || sameNet(p.net, net)) return p;
  return hidePublic(p);
}
