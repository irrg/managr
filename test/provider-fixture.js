// What a spaces provider shares under "spaces.current", built from
// Rift-shaped spaces (Rift's `get_workspaces` answer), for tests of the
// rail's provider hooks. No provider ships with Managr 0.1 (decision 0029);
// the spaces mod that built this value is parked on branch `spaces`.
//
// { index, name, apps (bundle ids with windows there, in window order),
// windows (their window server ids), elsewhere (bundle ids with windows
// only on other spaces), spaces (every space: { index, name, active,
// windows }, each window as windows() has them), at }; null when none is
// shown.
export function current(spaces = [], now = Date.now()) {
  const active = spaces.find((s) => s.is_active);
  if (!active) return null;
  const apps = [];
  const windows = [];
  for (const w of active.windows ?? []) {
    if (w.bundle_id && !apps.includes(w.bundle_id)) apps.push(w.bundle_id);
    if (w.window_server_id != null) windows.push(w.window_server_id);
  }
  const elsewhere = [];
  for (const s of spaces) {
    if (s === active) continue;
    for (const w of s.windows ?? []) if (w.bundle_id && !apps.includes(w.bundle_id) && !elsewhere.includes(w.bundle_id)) elsewhere.push(w.bundle_id);
  }
  const list = spaces.map((s) => ({ index: s.index, name: s.name ?? "", active: Boolean(s.is_active), windows: (s.windows ?? []).filter((w) => w.window_server_id != null).map(window) }));
  return { index: active.index, name: active.name ?? "", apps, windows, elsewhere, spaces: list, at: now };
}

function window(w) {
  const f = w.frame;
  return {
    id: w.window_server_id,
    pid: w.id?.pid ?? null,
    bundle: w.bundle_id ?? "",
    app: w.app_name ?? "",
    title: w.title ?? "",
    focused: Boolean(w.is_focused),
    frame: f ? { x: f.origin?.x ?? 0, y: f.origin?.y ?? 0, width: f.size?.width ?? 0, height: f.size?.height ?? 0 } : null,
  };
}
