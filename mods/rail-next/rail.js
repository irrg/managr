// Pure logic for the edge demo, testable in Node.

// The window's frame on the left edge of a screen's visible area.
export function edgeFrame(visible, width) {
  return { x: visible.x, y: visible.y, width, height: visible.height };
}

export const MIN = 40;
export const MAX = 320;

// The width while dragging the inner (right) edge: moving right widens.
export function dragWidth(drag, x) {
  return Math.max(MIN, Math.min(MAX, Math.round(drag.width + (x - drag.x))));
}

// A theme color ("#rrggbb" or "#rrggbbaa") at another opacity.
export function withAlpha(hex, alpha) {
  const a = Math.round(Math.max(0, Math.min(1, alpha)) * 255).toString(16).padStart(2, "0");
  return hex.slice(0, 7) + a;
}

// The apps to show: running ones minus macOS helpers, each with the Dock's
// badge for it (matched by name, as the Dock titles its items).
export function withBadges(apps, badges) {
  const byName = new Map(badges.map((b) => [b.name, b.badge]));
  return apps.filter((a) => !a.helper).map((a) => ({ ...a, badge: byName.get(a.name) ?? null }));
}

// A pop-up menu's frame beside an anchor (an icon, in screen points), top
// aligned with it: `count` rows of 28 with 6 of padding, 180 wide.
export function menuFrame(anchor, count) {
  return { x: anchor.x + anchor.width + 6, y: anchor.y, width: 180, height: count * 28 + 12 };
}
