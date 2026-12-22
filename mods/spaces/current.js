// Pure logic for what the spaces mod shares, testable in Node.

// The key the rail's "here" reads (mods/apps/apps.js has the same; mods
// can't import each other). See mods/README.md, "Spaces providers".
export const SPACE_KEY = "spaces.current";

// How often it's shared again, unchanged, so readers can tell it's live.
export const REFRESH_MS = 1000;

// The space shown, from the window engine's spaces(): { index, name, apps
// (bundle ids with windows there, in window order), windows (their window
// server ids), elsewhere (bundle ids with windows only on other spaces),
// at }; null when none is shown (the engine isn't answering).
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
  return { index: active.index, name: active.name ?? "", apps, windows, elsewhere, at: now };
}

// Whether to share `next` now: it changed (`at` aside), or the last one
// shared (`last`) is REFRESH_MS old.
export function shouldShare(last, next, now = Date.now()) {
  if (!last || !next) return last !== next;
  const same = JSON.stringify({ ...last, at: 0 }) === JSON.stringify({ ...next, at: 0 });
  return !same || now - last.at >= REFRESH_MS;
}
