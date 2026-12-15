// Pure logic for rail-next, testable in Node.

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

// The settings' items as what to draw: each mod with a stable key (its
// place in the list) and the props it gets (its own, plus where the
// window is, how wide, and which screen edge it's on), or a line. Anything else is dropped.
export function children(items, frame, width, side = "left") {
  return (Array.isArray(items) ? items : []).flatMap((item, i) => {
    if (item && item.line) return [{ line: true, key: `line-${i}` }];
    if (!item || typeof item.mod !== "string") return [];
    return [{ mod: item.mod, key: `item-${i}`, props: { ...(item.props ?? {}), frame, width, side } }];
  });
}
