// Pure logic for the edge menu, testable in Node.

// What the menu offers for an app: show, hide, quit, then a move to each
// space but the current one.
export function menuItems(app, spaces = []) {
  const moves = spaces.filter((s) => !s.is_active).map((s) => ({ id: `move:${s.index}`, title: `Move to ${s.name}` }));
  return [
    { id: "show", title: app.hidden ? "Show" : "Bring Forward" },
    { id: "hide", title: "Hide" },
    { id: "quit", title: "Quit" },
    ...moves,
  ];
}

// The app's windows on every space, by window server id.
export function windowsOf(bundle, spaces = []) {
  return spaces.flatMap((s) => s.windows).filter((w) => w.bundle_id === bundle && w.window_server_id != null).map((w) => w.window_server_id);
}

// Whether a point is outside a frame (a press there closes the menu).
export function outside(frame, p) {
  return p.x < frame.x || p.x > frame.x + frame.width || p.y < frame.y || p.y > frame.y + frame.height;
}

export const ROW = 28;
export const PAD = 6;
