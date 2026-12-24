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

// One capability a mod you added declares, in words; `broad` when it's
// high risk, which Preferences shows in the alert color; `sensitive` when
// it's personal but not risky (shown brighter than the rest).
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

// Writing mods with AI (Preferences › Mods › New Mod with AI…).

// A mod's folder name, as Managr makes one: lowercase letters, digits and
// single dashes, starting with a letter. Managr checks again.
export function validModName(name) {
  return /^[a-z](?:[a-z0-9]|-(?!-))*$/.test(name) && !name.endsWith("-") && name.length <= 40;
}

// The skill's row: what to say and which buttons to offer. `confirming`:
// asked whether to replace a SKILL.md that isn't Managr's.
export function skillView(s, confirming) {
  const install = { id: "skill-install", label: "Install the Managr skill for Claude Code", action: "install" };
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
  const install = { id: "cli-install", label: "Add managr to your shell", action: "install" };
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
      view = { text: `Managr can't add it: ${s.why ?? "it can't find its own program"}.`, tone: "alert", buttons: [] };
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
