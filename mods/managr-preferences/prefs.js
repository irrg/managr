// Pure logic for Managr Preferences, testable in Node.

// The mod to show first: `want` if it's installed, else the first.
export function pickSelected(mods, want) {
  if (mods.some((m) => m.name === want)) return want;
  return mods[0]?.name ?? null;
}

// How a permission's status looks: an icon and a tone ("good", "bad",
// "quiet").
export function statusLook(status) {
  if (status === "allowed") return { icon: "circle-check", tone: "good" };
  if (status === "denied") return { icon: "circle-x", tone: "bad" };
  if (status === "not_asked") return { icon: "circle-alert", tone: "quiet" };
  // Window access for some apps only (Choose Apps, macOS 27.3).
  if (status === "partial") return { icon: "circle-alert", tone: "bad" };
  return { icon: null, tone: "quiet" };
}

// The empty answer before Managr's first: nothing to list.
export const NO_PERMISSIONS = { managr: [], helpers: [], unused: [] };

// A permission's button (its System Settings page), or null when it's
// allowed.
export function permissionAction(p) {
  if (p.status === "allowed") return null;
  return { kind: "settings", label: "Open Settings" };
}

// Who uses a permission and for what, one line each: the mod's own
// reason, else "Music uses it". None: "No mod uses this now".
export function usedBy(mods) {
  if (!mods?.length) return ["No mod uses this now."];
  return mods.map((m) => m.why || `${m.title} uses it.`);
}

// Apps whose control lets a mod run anything on your Mac.
const RUNS_ANYTHING = ["com.apple.terminal", "com.googlecode.iterm2", "com.apple.systemevents", "com.apple.scripteditor2", "com.apple.shortcuts", "com.apple.shortcuts.events"];
// Browsers: control lets a mod act in your signed-in web pages.
const BROWSERS = [
  "com.apple.safari",
  "com.google.chrome",
  "company.thebrowser.browser",
  "com.microsoft.edgemac",
  "com.brave.browser",
  "org.mozilla.firefox",
  "com.kagi.kagimacos",
  "com.vivaldi.vivaldi",
  "com.operasoftware.opera",
];

// What each of Managr's own capabilities lets a mod do, in words.
export const OWN_CAPABILITIES = {
  windows: { title: "Window titles", does: "it lists your open windows with their titles, which can show what you're reading or writing, read with Managr's window access, and can bring one forward." },
  badges: { title: "Dock badges", does: "it reads the badges the Dock shows (unread counts), with Managr's window access." },
  signals: { title: "Signals", does: "it reads what wants you on Managr's signal bus and can open a signal, which runs its action (a link, an app or a command its sender set)." },
  agents: { title: "Herdr's agents", does: "it reads herdr's agents and terminals (names, folders, what they're doing) and can switch Herdr to one." },
  controlApps: { title: "Open, hide and quit apps", does: "it can open any app or bring it forward, hide or quit other apps, and close Managr's own windows (tiles)." },
  shared: { title: "Other mods' values", does: "it reads what any mod shares, and other mods' settings, not only the rail's state and its own." },
  managrSettings: { title: "Managr's settings", does: "it can change Managr's own settings: the rail's sections and routes, whether the Dock hides, popovers, pinned apps and the theme.", broad: true },
};

// One capability a mod declares, in words; `broad` when it's high risk,
// which Preferences marks with a quiet "High risk" badge on a mod you
// added (riskTag); `sensitive` when it's personal but not risky.
export function capabilityLine(c) {
  const why = c.why ?? "no reason given, so Managr refuses it";
  if (c.name === "location") {
    return {
      text: `Location (location): it reads your Wi-Fi network's name, which macOS treats as your location. ${why} Without it, the mod can't show the network's name.`,
      broad: false,
      sensitive: true,
    };
  }
  if (c.name === "network") {
    return {
      text: `Network details (network): it reads your Wi-Fi link (signal, channel, IP address, router) and how fast data moves. macOS doesn't ask for this, and nothing leaves your Mac. ${why}`,
      broad: false,
      sensitive: true,
    };
  }
  if (c.name === "publicIP") {
    return {
      text: `Public IP address (publicIP): it asks Cloudflare for your public address when you click, which tells Cloudflare that address and when. Nothing else is sent, and Managr keeps nothing. ${why}`,
      broad: false,
      sensitive: true,
    };
  }
  if (c.name === "clipboard") {
    return {
      text: `Clipboard (clipboard): it can put text on your clipboard, replacing what you copied last. It can't read what's there. ${why}`,
      broad: false,
      sensitive: true,
    };
  }
  // Managr's own facts and verbs (decision 0043): macOS doesn't ask for
  // these, so the mod's word and Managr's refusal are all there is.
  const own = OWN_CAPABILITIES[c.name];
  if (own) return { text: `${own.title} (${c.name}): ${own.does} ${why}`, broad: Boolean(own.broad), sensitive: true };
  if (c.name === "automation:*") {
    return { text: `Control any app (automation:*): it can run anything on your Mac. ${why}`, broad: true };
  }
  if (c.name === "runCode") {
    return { text: `Run code in apps it controls (runCode): it can run anything on your Mac. ${why}`, broad: true };
  }
  const app = c.name.startsWith("automation:") ? c.name.slice("automation:".length).toLowerCase() : null;
  if (app && RUNS_ANYTHING.includes(app)) {
    return { text: `${c.name}: it can run anything on your Mac. ${why}`, broad: true };
  }
  if (app && BROWSERS.includes(app)) {
    return { text: `${c.name}: it can act in your signed-in web pages. ${why}`, broad: true };
  }
  return { text: `${c.name}: ${why}`, broad: false };
}

// Whether Preferences marks a capability as high risk for a mod: only a
// broad one, and only on a mod you added (yours, a copy of a built-in
// included). Built-ins skip the capability check, so it would mean nothing.
export function showsRisk(m, cap) {
  return Boolean(m && !(m.builtIn && !m.yours) && capabilityLine(cap).broad);
}

// Writing mods with AI (Preferences › Mods › New Mod with AI…).

// A mod's folder name, as Managr makes one: lowercase letters, digits and
// single dashes, starting with a letter. Managr checks again.
export function validModName(name) {
  return /^[a-z](?:[a-z0-9]|-(?!-))*$/.test(name) && !name.endsWith("-") && name.length <= 40;
}

// The skill's row: what to say and which buttons to offer. `confirming`:
// asked whether to replace a SKILL.md that isn't Managr's.
export function skillView(s, confirming) {
  const install = { id: "skill-install", label: "Install", action: "install" };
  if (!s) return { text: "Looking…", buttons: [] };
  switch (s.state) {
    case "missing":
      return { text: "Not installed. It tells Claude Code where your mods live and how to check them, whenever you ask for a mod or a change to the rail.", buttons: [install] };
    case "current":
      return { text: `Installed and up to date: ${s.path}.`, buttons: [] };
    case "outdated":
      return { text: `Installed, but this Managr has a newer one: ${s.path}.`, buttons: [{ id: "skill-update", label: "Update", action: "install" }] };
    case "newer":
      return { text: `Installed by a newer Managr: ${s.path}. Left as it is.`, buttons: [] };
    case "foreign":
      if (confirming)
        return {
          text: `${s.path} isn't Managr's. Replace it with Managr's skill? What's there now is lost.`,
          tone: "alert",
          buttons: [
            { id: "skill-replace", label: "Replace", action: "replace" },
            { id: "skill-cancel", label: "Cancel", action: "cancel" },
          ],
        };
      return { text: `There's already a SKILL.md at ${s.path} that Managr didn't write.`, buttons: [{ ...install, action: "confirm" }] };
    default:
      return { text: `Managr won't install it: ${s.why ?? "something's in the way"}.`, tone: "alert", buttons: [] };
  }
}

// The command's row, the same way, plus the line to add to your shell's
// file when a new terminal won't find ~/.local/bin.
export function cliView(s, confirming) {
  const install = { id: "cli-install", label: "Add Command", action: "install" };
  if (!s) return { text: "Looking…", buttons: [], pathHelp: null };
  let view;
  switch (s.state) {
    case "missing":
      view = { text: `Not added. Managr makes ${s.path}, a link to its program, so an agent can run managr check and managr shot. No admin password.`, buttons: [install] };
      break;
    case "current":
      view = { text: `Added: ${s.path} links to Managr.`, buttons: [] };
      break;
    case "stale":
      view = { text: `Added, but ${s.path} points to an older copy of Managr. Update it to this one.`, buttons: [{ id: "cli-install", label: "Update", action: "install" }] };
      break;
    case "elsewhere":
      view = confirming
        ? {
            text: `${s.path} already points to another program. Point it to Managr instead? The other program isn't touched.`,
            buttons: [
              { id: "cli-replace", label: "Replace", action: "replace" },
              { id: "cli-cancel", label: "Cancel", action: "cancel" },
            ],
          }
        : { text: `${s.path} already points to another program (${s.target}).`, buttons: [{ ...install, action: "confirm" }] };
      break;
    case "file":
      view = { text: `${s.path} is a file of yours, so Managr leaves it alone. Rename or remove it to add Managr's.`, tone: "alert", buttons: [] };
      break;
    default:
      // Where Managr runs from (its disk image, a temporary or downloaded
      // copy): why says what's wrong and what to do.
      view = s.placement
        ? { text: `Not yet: ${s.why}`, tone: "alert", buttons: [] }
        : { text: `Managr can't add it: ${s.why ?? "it can't find its own program"}.`, tone: "alert", buttons: [] };
  }
  let pathHelp = null;
  if (s.state === "current" && s.onPath === false) pathHelp = { text: `~/.local/bin isn't on your PATH yet. Add this line to ${s.rcFile}, then open a new terminal:`, line: s.line };
  else if (s.state === "current" && s.onPath == null) pathHelp = { text: `If a new terminal can't find managr, add this line to ${s.rcFile}:`, line: s.line };
  return { ...view, pathHelp };
}

// Whether Preferences offers Remove for a mod: one you made, not a copy of
// a built-in (that has Use Built-in) and not one of Managr's own.
export function canRemove(m) {
  return Boolean(m?.yours && !m.builtIn && !m.fixed);
}

// Keep in Rail for a launchable mod's app (its tile's bundle id, `bundle`),
// as the app menu's Keep in Rail does for a running app: into the section
// that takes in running apps (the first apps section with `running`; the
// windows mod's `pinned` while the rail's `sections` isn't set), else the
// first apps section. Once kept by its exact id, Remove from Rail takes it
// out of the section that keeps it. { id: "keep" | "remove", edit: { block,
// key, value } }, or null when there's no apps section. Mods can't import
// each other: keptOf and withKept are mods/apps/apps.js's, and
// test/managr-preferences-keep.test.js checks they agree.
export function keptOf(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry)) return null;
  if (typeof entry.mod === "string") return entry.mod === "apps" ? (Array.isArray(entry.props?.apps) ? entry.props.apps : []) : null;
  if ("apps" in entry || entry.running === true) return Array.isArray(entry.apps) ? entry.apps : [];
  return null;
}

export function withKept(entry, list) {
  if (typeof entry.mod === "string") return { ...entry, props: { ...(entry.props ?? {}), apps: list } };
  return { ...entry, apps: list };
}

export function railKeep(rawSections, pinned, bundle) {
  if (typeof bundle !== "string" || !bundle) return null;
  const sections = Array.isArray(rawSections) && rawSections.length > 0 ? rawSections : null;
  const strings = (l) => (Array.isArray(l) ? l.filter((p) => typeof p === "string" && p) : null);
  const lists = sections ? sections.map((e) => strings(keptOf(e))) : [strings(pinned) ?? []];
  const same = (p) => !p.includes("*") && p.toLowerCase() === bundle.toLowerCase();
  const write = (i, list) => (sections ? { block: "rail", key: "sections", value: sections.map((e, j) => (j === i ? withKept(e, list) : e)) } : { block: "windows", key: "pinned", value: list });
  const at = lists.findIndex((l) => l?.some(same));
  if (at >= 0) return { id: "remove", edit: write(at, lists[at].filter((p) => !same(p))) };
  const takesRunning = (e) => keptOf(e) !== null && (e.running === true || e.props?.running === true);
  let i = sections ? sections.findIndex(takesRunning) : 0;
  if (i < 0) i = lists.findIndex((l) => l !== null);
  if (i < 0) return null;
  return { id: "keep", edit: write(i, [...lists[i], bundle]) };
}

// ---------------------------------------------------------------------------
// The pages (docs/design/2026-12-23/components.md §7): each with its title,
// the one line under it, and its sidebar icon.

export const PAGES = [
  { id: "rail", title: "Rail", line: "Where it sits, and what happens to the Dock.", icon: "panel-left", color: "gray" },
  { id: "mods", title: "Mods", line: "Everything Managr shows is a mod. Click one for its settings.", icon: "blocks", color: "blue" },
  { id: "theme", title: "Theme", line: "Colors, type and sizes, for the rail and every mod.", icon: "palette", color: "purple" },
  { id: "permissions", title: "Permissions", line: "What Managr may do, and which mod needs it.", icon: "shield-check", color: "green" },
  { id: "ai", title: "Write Mods with AI", line: "Describe a mod and your coding agent writes it.", icon: "sparkles", color: "orange" },
];

// Where Preferences opens: a page by id, or "mod:<name>" for one mod's
// page; anything else is the Rail page. { page, mod }.
export function startPage(want) {
  if (typeof want === "string" && want.startsWith("mod:") && want.length > 4) return { page: "mod", mod: want.slice(4) };
  return { page: PAGES.some((p) => p.id === want) ? want : "rail", mod: null };
}

// The sidebar page a page belongs to (one mod's page is under Mods).
export const sidebarPage = (page) => (page === "mod" ? "mods" : page);

// ---------------------------------------------------------------------------
// Mods

// The icon tile's colour for a mod: Managr's own have theirs, any other
// gets one from its name, so it keeps it.
const TILE = { calendar: "orange", wifi: "blue", music: "purple", trash: "gray", window: "purple", apps: "blue", rail: "gray", popover: "teal", preferences: "gray", setup: "orange", titlebar: "gray", windows: "gray" };
const COLORS = ["blue", "green", "orange", "purple", "teal", "gray"];
export function tileColor(name) {
  if (TILE[name]) return TILE[name];
  let h = 0;
  for (const ch of String(name)) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  return COLORS[h % COLORS.length];
}

// The mods in the rail, by name, from the rail's settings (defaults filled
// in): its sections' mods (an apps section is the apps mod), else its
// items; and the mods routes put in place of an app's icon.
export function railMods(rail) {
  const out = new Set();
  const sections = Array.isArray(rail?.sections) && rail.sections.length > 0 ? rail.sections : null;
  if (sections) {
    for (const s of sections) {
      if (!s || typeof s !== "object") continue;
      if (typeof s.mod === "string") out.add(s.mod);
      else if (Array.isArray(s.items)) s.items.forEach((i) => typeof i === "string" && out.add(i));
      else if ("apps" in s || s.running === true) out.add("apps");
    }
  } else {
    out.add("apps");
    for (const i of Array.isArray(rail?.items) ? rail.items : []) if (typeof i === "string") out.add(i);
  }
  for (const r of Array.isArray(rail?.routes) ? rail.routes : []) if (r && typeof r.mod === "string" && r.mod !== "none") out.add(r.mod);
  return out;
}

// The mods a host's settings say it holds, by name: the rail's from
// railMods (its sections, items and routes), any other host's from its
// `routes` (the mods routes put in its place; "none" is no mod).
export function declaredMods(host, block) {
  if (host === "rail") return railMods(block);
  const out = new Set();
  for (const r of Array.isArray(block?.routes) ? block.routes : []) if (r && typeof r.mod === "string" && r.mod !== "none") out.add(r.mod);
  return out;
}

// A host's title as a place in a sentence: "Rail" is "the rail"; a title
// with capitals past its first letter ("Mission Control") keeps them.
// Managr words a mod's placements the same way (manifest.rs, host_phrase).
export function hostPhrase(title) {
  const s = String(title ?? "").trim();
  if (!s) return "the host";
  const rest = s.slice(1);
  return /[A-Z]/.test(rest) ? `the ${s}` : `the ${s[0].toLowerCase()}${rest}`;
}

// The hosts and the mods each holds: every mod marked `host`, and any
// mod Managr says embeds others (`hosted`, hostedMods(): what each shows
// now, or null), each holding what it shows plus what its settings place
// in it (declaredMods; `settingsOf(name)` reads a block) and what it, or a
// mod it holds, opens as a surface (`opens`).
// Only mods in the list, never the host itself. Most held first, then by
// title: { name, title, heading ("In the rail"), place ("the rail"), holds: [names] }.
export function hostHoldings(mods, hosted, settingsOf) {
  const list = mods ?? [];
  const known = new Set(list.map((m) => m.name));
  const names = new Set(list.filter((m) => m.host).map((m) => m.name));
  for (const [h, held] of Object.entries(hosted ?? {})) if (known.has(h) && Array.isArray(held) && held.length) names.add(h);
  const out = [];
  for (const name of names) {
    const m = list.find((x) => x.name === name);
    const held = new Set([...(Array.isArray(hosted?.[name]) ? hosted[name] : []), ...declaredMods(name, settingsOf(name))]);
    // And what it, or a mod it holds, opens as a surface (mod.json `opens`).
    for (const n of [name, ...held]) for (const o of list.find((x) => x.name === n)?.opens ?? []) held.add(o);
    held.delete(name);
    const place = hostPhrase(m?.title ?? name);
    out.push({ name, title: m?.title ?? name, place, heading: `In ${place}`, holds: [...held].filter((n) => known.has(n)) });
  }
  return out.sort((a, b) => b.holds.length - a.holds.length || a.title.localeCompare(b.title));
}

// The Mods page's groups: mods that need a look (a problem); one group per
// host, of the mods it holds (each mod in the first host that holds it);
// those that open as an app (`launch`) or are drawn in those apps' windows
// (`inTiles`: the title bar, a stack's parts); those shown nowhere; Managr's own
// (always on). Never Preferences itself.
export function modGroups(mods, hosts, self = "managr-preferences") {
  const list = (mods ?? []).filter((m) => m && m.name !== self);
  const look = list.filter((m) => m.problem);
  const free = list.filter((m) => !m.problem && !m.fixed);
  const placed = new Set();
  const byHost = (hosts ?? []).map((h) => {
    const held = new Set(h.holds);
    const group = free.filter((m) => held.has(m.name) && !placed.has(m.name));
    group.forEach((m) => placed.add(m.name));
    return { ...h, mods: group };
  });
  const app = free.filter((m) => !placed.has(m.name) && (m.launch || m.inTiles));
  app.forEach((m) => placed.add(m.name));
  return {
    look,
    hosts: byHost.filter((h) => h.mods.length),
    app,
    nowhere: free.filter((m) => !placed.has(m.name)),
    managr: list.filter((m) => !m.problem && m.fixed),
  };
}

// ---------------------------------------------------------------------------
// One mod's settings, as controls (from its mod.json `settings` schema)

// Whether a setting counts as on, for one that needs it: a switch that's
// on, or any other set to something (not null, empty or false).
export function isOn(v) {
  if (v === true) return true;
  if (v === false || v === null || v === undefined || v === "") return false;
  if (Array.isArray(v)) return v.length > 0;
  return true;
}

// The providers a setting can need (manifest.rs KINDS): those are offered
// only while one is on, so their settings arrive already filtered.
const KINDS = ["spaces"];

// A setting's title as a label and the rest: the first clause, then what
// follows it (for the row's subtitle). "Icon size, in 4 pt steps; drag…"
// is "Icon size", "In 4 pt steps; drag…".
export function splitTitle(title) {
  const t = String(title ?? "").trim();
  const m = t.match(/^(.+?)(?:[,;:(]\s*|\.\s+)(.+)$/);
  if (!m || m[1].length < 3) return { label: t, note: null };
  const rest = m[2].replace(/\)$/, "").trim();
  return { label: m[1].trim(), note: rest ? rest[0].toUpperCase() + rest.slice(1) : null };
}

// What each setting is drawn as: a toggle (boolean), a choice (rows to
// pick from), a number or text field, or "editor" (lists and objects: the
// JSON editor). A setting whose `needs` names another of the mod's
// settings is disabled until that one is on. In schema order.
export function settingControls(schema, values) {
  const out = [];
  for (const [key, f] of Object.entries(schema ?? {})) {
    if (!f || typeof f !== "object") continue;
    const kind = { boolean: "toggle", choice: "choice", number: "number", string: "text" }[f.type] ?? "editor";
    const needs = typeof f.needs === "string" && !KINDS.includes(f.needs) && f.needs !== key && f.needs in schema ? f.needs : null;
    const { label, note } = splitTitle(f.title ?? key);
    out.push({
      key,
      kind,
      label,
      note,
      title: f.title ?? key,
      value: values?.[key] ?? f.default ?? null,
      options: Array.isArray(f.options) ? f.options : [],
      unit: f.unit ?? null,
      min: typeof f.min === "number" ? f.min : null,
      max: typeof f.max === "number" ? f.max : null,
      needs,
      disabled: needs !== null && !isOn(values?.[needs] ?? schema[needs]?.default),
    });
  }
  return out;
}

// A number field's text as the setting's value: a number (in range), null
// for empty (unset), or { error }.
export function parseNumber(text, c) {
  const s = String(text ?? "").trim();
  if (s === "") return null;
  const n = Number(s);
  if (!Number.isFinite(n)) return { error: "Type a number." };
  if (c?.min !== null && c?.min !== undefined && n < c.min) return { error: `At least ${c.min}${c.unit ? ` ${c.unit}` : ""}.` };
  if (c?.max !== null && c?.max !== undefined && n > c.max) return { error: `At most ${c.max}${c.unit ? ` ${c.unit}` : ""}.` };
  return n;
}

// An option as words: "start" is "Start", "show_all" is "Show all".
export function optionWords(o) {
  const s = String(o).replace(/[_-]+/g, " ");
  return s ? s[0].toUpperCase() + s.slice(1) : s;
}

// ---------------------------------------------------------------------------
// Permissions

// A permission's icon tile, by its key.
export function permissionIcon(key) {
  if (key === "accessibility") return { icon: "app-window", color: "blue" };
  if (key === "calendar") return { icon: "calendar", color: "orange" };
  if (key === "location") return { icon: "map-pin", color: "blue" };
  if (key === "screenRecording") return { icon: "monitor", color: "purple" };
  if (String(key).startsWith("automation:")) return { icon: "workflow", color: "gray" };
  return { icon: "lock", color: "gray" };
}

// How managr/ui's permission() ends a row for a status: allowed; denied
// (Open Settings…); "partial" (window access for some apps only); needed
// (Allow, for window access, which setup asks for); else asked for where
// it's used ("When needed").
export function permissionState(p) {
  if (p?.status === "allowed") return "allowed";
  if (p?.status === "denied") return p.key === "accessibility" ? "needed" : "denied";
  if (p?.status === "partial") return "partial";
  return "later";
}

// A permission's reason with who uses it: "Shows your next event. Used by
// Calendar."
export function permissionWhy(p) {
  const who = (p?.mods ?? []).map((m) => m.title).filter(Boolean);
  const why = String(p?.why ?? "").trim();
  if (!who.length) return why;
  const names = who.length === 1 ? who[0] : `${who.slice(0, -1).join(", ")} and ${who.at(-1)}`;
  return `${why}${why ? " " : ""}Used by ${names}.`;
}

// The permission (Managr's, by key) a capability uses, or null for one
// macOS doesn't ask about (network facts, the public IP, the clipboard).
export function capabilityKey(name) {
  if (["calendar", "location", "screenRecording"].includes(name)) return name;
  if (String(name).startsWith("automation:") && name !== "automation:*") return name;
  return null;
}

// A capability's name in words, for a mod's page.
export function capabilityTitle(name) {
  const plain = { calendar: "Calendars", location: "Location", screenRecording: "Screen Recording", network: "Network details", publicIP: "Public IP address", clipboard: "Clipboard", runCode: "Run code in apps", "automation:*": "Control any app" };
  if (plain[name]) return plain[name];
  if (OWN_CAPABILITIES[name]) return OWN_CAPABILITIES[name].title;
  if (String(name).startsWith("automation:")) return `Control ${name.slice("automation:".length)}`;
  return String(name);
}

// ---------------------------------------------------------------------------
// Themes

// A theme's name as a title: "managr" is "Managr", "my-blue" "My blue".
export const themeTitle = (name) => optionWords(name);

// The four swatches a theme's row shows: the rail, the window, text and
// the accent, in one appearance's colours.
export const SWATCHES = ["rail", "surface", "fg", "accent"];
export function swatches(theme, dark) {
  const roles = theme?.[dark ? "dark" : "light"];
  return roles ? SWATCHES.map((r) => roles[r]).filter(Boolean) : [];
}

// ---------------------------------------------------------------------------
// Write Mods with AI

// Words that don't name a mod.
const FILLER = new Set(["a", "an", "the", "my", "me", "i", "of", "for", "to", "and", "or", "in", "on", "at", "how", "what", "when", "which", "that", "it", "is", "are", "was", "with", "show", "shows", "showing", "long", "last", "its", "this", "from"]);

// A mod's folder name from what it should do: its first few telling words
// ("Show how long my last build took" is "build-took"), letters and digits
// only, as validModName wants; "my-mod" if nothing's left.
export function ideaName(text) {
  const words = String(text ?? "")
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9\s-]/g, " ")
    .split(/[\s-]+/)
    .filter((w) => w && !FILLER.has(w));
  let name = "";
  for (const w of words) {
    const next = name ? `${name}-${w}` : w;
    if (next.length > 24) break;
    name = next;
    if (name.split("-").length >= 3) break;
  }
  name = name.replace(/^[^a-z]+/, "");
  return validModName(name) ? name : "my-mod";
}

// The prompt copied for a new mod: Managr's, then what you said it should
// do.
export function promptWithIdea(prompt, idea) {
  const what = String(idea ?? "").trim();
  return what ? `${prompt}\n\nWhat it should do: ${what}` : prompt;
}
