// Pure logic for the Menu Bar mod: tested in Node (test/menubar-widget.test.js).

// Rows to draw for a menu: each entry with its depth and path (indexes down
// through submenus). Separators (no title, no submenu) become { separator }.
// Submenus show only when their path key is in `open`.
export function rows(entries, open = new Set(), depth = 0, prefix = []) {
  const out = [];
  for (const e of entries ?? []) {
    const path = [...prefix, e.index];
    const key = path.join(".");
    if (!e.title && !e.children) {
      out.push({ separator: true, key, depth });
      continue;
    }
    const submenu = Array.isArray(e.children) && e.children.length > 0;
    out.push({ key, path, depth, title: e.title, enabled: e.enabled !== false, checked: !!e.checked, submenu, open: submenu && open.has(key) });
    if (submenu && open.has(key)) out.push(...rows(e.children, open, depth + 1, path));
  }
  // No separators at either end or twice in a row.
  return out.filter((r, i, all) => !r.separator || (i > 0 && i < all.length - 1 && !all[i - 1].separator));
}

// What the list shows for an item: its title, or its app's name.
export function label(item) {
  return titleParts(item).name;
}

// A title on several lines (OneDrive's "OneDrive\nBacked up and synced"):
// the first line is the name, the rest its state. A describer mod's
// answer (item.described) goes over both.
export function titleParts(item) {
  const lines = String(item?.title || "").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  const d = item?.described;
  const name = d?.name || lines[0] || item?.app || item?.bundle || "Item";
  const state = typeof d?.state === "string" ? d.state : lines.slice(1).join(" · ");
  return { name, state: state || null };
}

// What describeItems() is given for an item: who it is and its title.
export function describable(item) {
  const id = String(item?.id ?? "");
  return { id, bundle: item?.bundle ?? "", app: item?.app ?? "", ident: id.split("|")[1] ?? "", title: item?.title ?? "" };
}

// The items with describer mods' answers (one per item, in order, or null)
// as `described`; a missing or short list leaves the rest undescribed.
export function withDescriptions(items, answers) {
  const list = Array.isArray(answers) ? answers : [];
  return (items ?? []).map((item, i) => {
    const { described: _old, ...rest } = item;
    const d = list[i];
    return d && typeof d === "object" ? { ...rest, described: d } : rest;
  });
}

// A fingerprint of the item list, to redraw only when it changes.
export function fingerprint(items) {
  return (items ?? []).map((i) => `${i.id}:${i.title}${i.described ? ":" + JSON.stringify(i.described) : ""}`).join("\n");
}

// An item as a symbol: a Lucide icon, a short state and a name. A
// describer mod's answer (item.described) comes first: with an icon, any
// item is a symbol; without, it renames Apple's or changes their state.
// Null for an item drawn with its app's icon.
export function symbol(item, battery = null, network = null) {
  const sym = appleSymbol(item, battery, network);
  const d = item?.described;
  if (!d) return sym;
  const base = sym ?? titleParts(item);
  const over = { name: d.name || base.name, state: typeof d.state === "string" ? d.state : base.state || "" };
  if (d.icon) return { icon: d.icon, ...over };
  return sym ? { ...sym, ...over } : null;
}

// Apple's own items (com.apple.menuextra.<name>), from the item's title
// ("Wi-Fi, connected, 3 bars"). `battery` is battery()'s answer, `network`
// wifiName()'s. Null for any other item.
function appleSymbol(item, battery, network) {
  const id = String(item?.bundle || item?.id || "");
  if (!id.startsWith("com.apple.menuextra.")) return null;
  const kind = id.slice("com.apple.menuextra.".length).split("|")[0].toLowerCase();
  const parts = String(item.title || "").split(",").map((s) => s.trim()).filter(Boolean);
  const rest = parts.slice(1).join(", ").toLowerCase();
  const name = parts[0] || item.app || kind;
  const percent = (s) => {
    const m = /(\d+)\s*%/.exec(s);
    return m ? Number(m[1]) : null;
  };
  const is = (...words) => words.some((w) => kind.includes(w));
  if (is("wifi")) {
    if (/not connected|\boff\b|disconnected/.test(rest)) return { icon: "wifi-off", state: "Off", name };
    // The network's name when Managr knows it, else just Connected.
    const joined = network || "Connected";
    const m = /(\d+)\s*bars?/.exec(rest);
    if (!m) return { icon: "wifi", state: network || /connected/.test(rest) ? joined : "", name };
    const bars = Number(m[1]);
    const icon = bars >= 3 ? "wifi" : bars === 2 ? "wifi-high" : bars === 1 ? "wifi-low" : "wifi-zero";
    // The icon shows the bars; the words say only what it can't.
    const weak = network ? `${network} · weak signal` : "Weak signal";
    return { icon, state: bars <= 1 ? weak : joined, name };
  }
  if (is("battery")) {
    const p = battery?.percent ?? percent(rest);
    const icon = battery?.charging ? "battery-charging" : p == null ? "battery" : p >= 67 ? "battery-full" : p >= 34 ? "battery-medium" : "battery-low";
    return { icon, state: p == null ? "" : `${Math.round(p)}%`, name };
  }
  if (is("sound", "volume", "audio")) {
    const p = percent(rest);
    const muted = /mute/.test(rest) || p === 0;
    const icon = muted ? "volume-x" : p != null && p < 50 ? "volume-1" : "volume-2";
    return { icon, state: muted ? "Muted" : p == null ? "" : `${p}%`, name };
  }
  if (is("bluetooth")) {
    const off = /\boff\b/.test(rest);
    return { icon: off ? "bluetooth-off" : "bluetooth", state: off ? "Off" : /\bon\b/.test(rest) ? "On" : "", name };
  }
  const plain = [
    [["focus"], "moon"],
    [["controlcenter", "control"], "sliders-horizontal"],
    [["clock"], "clock"],
    [["siri"], "sparkles"],
    [["spotlight"], "search"],
    [["nowplaying"], "music"],
    [["screenmirroring", "airplay"], "cast"],
    [["textinput", "keyboard", "input"], "keyboard"],
  ];
  const found = plain.find(([words]) => is(...words));
  return found ? { icon: found[1], state: "", name } : null;
}

// The time as "7:24 PM", built by hand: the mod runtime's
// toLocaleTimeString ignores its options and adds seconds.
export function clockText(now = new Date()) {
  const h = now.getHours();
  return `${h % 12 || 12}:${String(now.getMinutes()).padStart(2, "0")} ${h < 12 ? "AM" : "PM"}`;
}

// What a wide band row says beside an icon: the name, then its state, or
// for the clock the time itself.
export function bandLine(item, sym, now = new Date()) {
  if (sym?.icon === "clock") return { name: clockText(now), state: null };
  if (sym) return { name: sym.name, state: sym.state || null };
  return titleParts(item);
}
