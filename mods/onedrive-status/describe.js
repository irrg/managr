// OneDrive status: OneDrive's menu bar item says "OneDrive\nBacked up and
// synced"; the menu bar band shows "OneDrive" and "Synced". A describer:
// plain JS, item in, words out (mods/README.md, section 12). Tested in Node
// (test/onedrive-status.test.js).

// Each state OneDrive's second line can say, first match wins: trouble
// before pausing, pausing before syncing, syncing before done.
const STATES = [
  [/sign(ed)? (in|out)|error|problem|can.?t|cannot|couldn.?t|not sync|not signed|action|attention|blocked|full|locked|stopped/, { state: "Needs attention", icon: "triangle-alert" }],
  [/paused/, { state: "Paused", icon: "pause" }],
  [/syncing|uploading|downloading|processing|looking for changes|updating|preparing/, { state: "Syncing" }],
  [/backed up|up to date|synced/, { state: "Synced" }],
];

export function describe(item) {
  const lines = String(item?.title ?? "").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  const status = lines.slice(1).join(" ").toLowerCase();
  const found = STATES.find(([words]) => words.test(status));
  // Anything new keeps OneDrive's own words, under a short name.
  return found ? { name: "OneDrive", ...found[1] } : { name: "OneDrive" };
}
