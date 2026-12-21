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
  return { icon: null, tone: "quiet" };
}

// The empty answer before Managr's first: nothing to list.
export const NO_PERMISSIONS = { managr: [], helpers: [], unused: [] };

// What a permission's button does, or null when it's allowed: Managr's
// Open panel ("allow") or its System Settings page ("settings").
export function permissionAction(p) {
  if (p.status === "allowed") return null;
  return p.action === "allow" ? { kind: "allow", label: "Allow…" } : { kind: "settings", label: "Open Settings" };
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
      text: `Location (location): it reads your Wi-Fi network's name, which macOS treats as your location. ${why} Without it, the rail shows Connected instead of the network's name.`,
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
