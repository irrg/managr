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
