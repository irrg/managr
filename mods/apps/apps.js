// Pure logic for the app container, testable in Node.

// The apps a container shows, by what it holds:
// - "pinned": the pinned bundles, in order, running or not
// - "unpinned": running apps that aren't pinned
// - "running": every running app
// Helpers (no Dock icon) never show. Each gets the Dock's badge for it,
// matched by name as the Dock titles its items.
export function appsFor(holds, running, pinned, badges, iconOf) {
  const shown = running.filter((a) => !a.helper);
  const byBundle = new Map(shown.map((a) => [a.bundle, a]));
  let list;
  if (holds === "pinned") {
    list = pinned.map(
      (b) => byBundle.get(b) ?? { bundle: b, name: b.split(".").pop(), icon: iconOf(b), running: false, active: false, hidden: false },
    );
  } else if (holds === "unpinned") {
    const set = new Set(pinned);
    list = shown.filter((a) => !set.has(a.bundle));
  } else {
    list = shown;
  }
  const badge = new Map(badges.map((b) => [b.name, b.badge]));
  return list.map((a) => ({ running: true, ...a, badge: badge.get(a.name) ?? null }));
}

// A pop-up menu's frame beside an anchor (an icon, in screen points), top
// aligned with it: `count` rows of 28 with 6 of padding, 180 wide.
export function menuFrame(anchor, count) {
  return { x: anchor.x + anchor.width + 6, y: anchor.y, width: 180, height: count * 28 + 12 };
}

// Where an app's popover opens: beside the icon (screen points), toward
// the screen's middle, its top a little above the icon's. Its height
// follows what it shows.
export function popFrame(anchor) {
  return { x: anchor.x + anchor.width + 10, y: anchor.y - 8, width: 300, height: 60 };
}

// An app's badge: how many signals want you in it (urgent if any is
// high), else the Dock's badge, else none.
export function badgeFor(bundle, signals, dockBadge) {
  const mine = signals.filter((s) => s.app === bundle);
  if (mine.length) return { text: String(mine.length), urgent: mine.some((s) => s.urgency === "high") };
  if (dockBadge) return { text: dockBadge, urgent: true };
  return null;
}

// Where the running dot sits around a 40 pt icon: on the rail's outer
// edge (toward the screen's edge), centered along the icon, as the Dock
// does. As { top | bottom | left | right } offsets in points.
export function dotPlace(side) {
  if (side === "left") return { left: -6, top: 18 };
  if (side === "right") return { right: -6, top: 18 };
  return { bottom: -5, left: 18 };
}
