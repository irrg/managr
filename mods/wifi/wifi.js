// Pure logic for the Wi-Fi mod: tested in Node (test/wifi-widget.test.js).

// A signal's strength from its RSSI (dBm): bars 0–3 and a word. Null for
// no reading.
export function quality(rssi) {
  if (typeof rssi !== "number" || !Number.isFinite(rssi) || rssi === 0) return null;
  if (rssi >= -60) return { bars: 3, word: "Good" };
  if (rssi >= -70) return { bars: 2, word: "Fair" };
  return { bars: rssi >= -80 ? 1 : 0, word: "Weak" };
}

// The Lucide icon for a link (wifiInfo()'s answer; null when not joined).
export function barsIcon(info) {
  if (!info) return "wifi-off";
  const q = quality(info.rssi);
  if (!q) return "wifi-zero";
  return ["wifi-zero", "wifi-low", "wifi-high", "wifi"][q.bars];
}

// Bytes a second as words: "1.2 MB/s", "340 KB/s", "12 B/s" (decimal
// units, as macOS counts network traffic); `short` gives "1.2M", "340K".
// A dash for no reading.
export function rateText(bps, short = false) {
  if (typeof bps !== "number" || !Number.isFinite(bps) || bps < 0) return "—";
  const units = ["B", "K", "M", "G"];
  let v = bps;
  let i = 0;
  while (v >= 999.5 && i < units.length - 1) {
    v /= 1000;
    i += 1;
  }
  const n = i === 0 || v >= 10 ? String(Math.round(v)) : v.toFixed(1);
  if (short) return `${n}${units[i]}`;
  return `${n} ${i === 0 ? "B" : units[i] + "B"}/s`;
}

// The card's lines about the link, as [label, value] pairs.
export function details(info) {
  if (!info) return [];
  const q = quality(info.rssi);
  const out = [];
  out.push(["Signal", q ? `${info.rssi} dBm · ${q.word}` : "—"]);
  if (typeof info.noise === "number" && info.noise !== 0) out.push(["Noise", `${info.noise} dBm`]);
  const where = [info.band ? `${info.band} GHz` : null, info.width ? `${info.width} MHz` : null].filter(Boolean).join(", ");
  if (info.channel) out.push(["Channel", where ? `${info.channel} (${where})` : String(info.channel)]);
  if (typeof info.txRate === "number" && info.txRate > 0) out.push(["Link speed", `${Math.round(info.txRate)} Mbps`]);
  if (info.security) out.push(["Security", info.security]);
  if (info.ip) out.push(["IP address", info.ip]);
  if (info.router) out.push(["Router", info.router]);
  return out;
}

// The last `max` readings, with `value` added (null for none).
export const HISTORY = 30;
export function pushed(list, value, max = HISTORY) {
  const out = [...(list ?? []), typeof value === "number" && Number.isFinite(value) ? value : null];
  return out.slice(Math.max(0, out.length - max));
}

// A sparkline's bar heights, in points: each reading as a share of
// `scale` (or of the largest reading) times `height`. A reading above
// nothing shows at least 1 pt; none shows 0. Always `max` bars, oldest
// first, padded with 0 at the start.
export function spark(list, height, scale = null, max = HISTORY) {
  const values = (list ?? []).slice(-max);
  const top = scale ?? Math.max(0, ...values.filter((v) => typeof v === "number"));
  const bars = values.map((v) => {
    if (typeof v !== "number" || v <= 0 || top <= 0) return 0;
    return Math.max(1, Math.round((Math.min(v, top) / top) * height));
  });
  return [...Array(Math.max(0, max - bars.length)).fill(0), ...bars];
}

// Polling only while drawn. `drawn` is when it last drew, `asked` when it
// last asked to redraw. Asked and not drawn since: it isn't showing, so
// "skip". Not drawn for `probe` ms: ask once ("probe") and see. Else "poll".
export const PROBE = 3000;
export function pollStep(drawn, asked, now, probe = PROBE) {
  if (asked > drawn) return "skip";
  if (now - drawn >= probe) return "probe";
  return "poll";
}

// What the card's title says: the network's name, or Wi-Fi.
export function title(info) {
  if (!info) return "Wi-Fi";
  return info.ssid || "Wi-Fi";
}
