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

// One capability a mod you added declares, in words; `broad` when it may
// control any app (automation:*), which Preferences shows as a warning.
export function capabilityLine(c) {
  const why = c.why ?? "no reason given, so Managr refuses it";
  if (c.name === "automation:*") {
    return { text: `Control any app (automation:*): it can script every app you allow it to, not only the ones it names. ${why}`, broad: true };
  }
  return { text: `${c.name}: ${why}`, broad: false };
}
