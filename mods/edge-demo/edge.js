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
