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

export function dbm(v) {
  return typeof v === "number" && Number.isFinite(v) ? `${Math.round(v)} dBm` : "–";
}

// How long the sparkline looks back.
export const WINDOW_MS = 60_000;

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
