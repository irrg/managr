// Pure logic for the spaces mod, testable in Node: two-finger swipes on the
// spaces switch spaces, and a sized row slides to keep the current one in
// view, as the Rust Rail's (swipe.rs).

// How far, in points, before a swipe counts.
export const DISTANCE = 60;

// One gesture switches at most one space, once it has gone far enough,
// mostly one way; momentum after the fingers lift is the same gesture.
export class Swipe {
  constructor() {
    this.reset();
  }

  reset() {
    this.dx = 0;
    this.dy = 0;
    this.done = false;
  }

  // One scroll step ("started", "moved", "ended"): +1 for the next space
  // (right or down), -1 for the previous, once per gesture; else null.
  feed(dx, dy, phase) {
    if (phase === "started") this.reset();
    if (this.done) return null;
    this.dx += dx;
    this.dy += dy;
    let along;
    if (Math.abs(this.dx) >= Math.abs(this.dy) * 2) along = this.dx;
    else if (Math.abs(this.dy) >= Math.abs(this.dx) * 2) along = this.dy;
    else return null;
    if (Math.abs(along) < DISTANCE) return null;
    this.done = true;
    return along < 0 ? -1 : 1;
  }
}

// The space to switch to, within 0..count; null to stay.
export function target(active, step, count) {
  const next = active + step;
  return next >= 0 && next < count && next !== active ? next : null;
}

// The first one to show in a row that fits `fit`, so `active` is in view:
// unchanged if it already is, else moved just enough.
export function visibleFrom(first, active, fit) {
  fit = Math.max(1, fit);
  if (active < first) return active;
  if (active >= first + fit) return active + 1 - fit;
  return first;
}

// A space's hover tag: its name (yours, else the window engine's) and its
// shortcut, ⌥1 to ⌥9.
export function spaceTag(index, defs = [], engineName = "") {
  return { title: defs[index]?.name ?? engineName ?? `Space ${index + 1}`, hint: index < 9 ? `⌥${index + 1}` : null };
}

// Where a tag sits: beside the anchor (centered on it) toward the screen's
// middle, above it on the bottom; `width` wide, its pill drawn at the end
// facing the anchor.
export const TAG_WIDTH = 240;
export function tagFrame(anchor, side = "left") {
  const h = 28;
  const y = anchor.y + Math.round((anchor.height - h) / 2);
  if (side === "right") return { x: anchor.x - 10 - TAG_WIDTH, y, width: TAG_WIDTH, height: h };
  if (side === "bottom") return { x: anchor.x - 8, y: anchor.y - 10 - h, width: TAG_WIDTH, height: h };
  return { x: anchor.x + anchor.width + 10, y, width: TAG_WIDTH, height: h };
}
