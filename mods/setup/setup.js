// Pure logic for setup (docs/design/2026-12-23/components.md §6), testable
// in Node: the steps, what the Windows step shows, its instructions, and
// where the card sits beside the rail.

export const STEPS = ["rail", "windows", "dock"];
export const STEP_NAMES = { rail: "Rail", windows: "Windows", dock: "Dock" };
export const EDGES = ["left", "bottom", "right"];
export const EDGE_NAMES = { left: "Left", bottom: "Bottom", right: "Right" };

// Where it opens: the step asked for, else the rail's.
export function startStep(step) {
  return [...STEPS, "finished"].includes(step) ? step : "rail";
}

// Setup ran to the end before: every step shows done, and any can be
// clicked.
export function isRerun(record) {
  return record?.done === true;
}

// The first launch: no record, or Managr's mark of one (`first`) not yet
// done or put off. Only then does the rail go to the Dock's edge by itself
// (the default choice).
export function isFirstLaunch(record) {
  if (record === null || record === undefined) return true;
  return record.first === true && record.done === undefined && record.later === undefined;
}

// The rail's edge as setup shows it: the `side` setting, if it's one of
// the three.
export function edgeOf(side) {
  return EDGES.includes(side) ? side : "right";
}

// Window access as setup reads it: allowed, partial or denied (anything
// else, a check's null included, is denied).
export function accessOf(access) {
  const status = ["allowed", "partial", "denied"].includes(access?.status) ? access.status : "denied";
  return { status, page: access?.page || "System Settings", byHand: access?.byHand !== false, url: access?.url ?? null };
}

// What the Windows step shows: "allowed", "skipped" (opened from the
// gear after Not Now, until Allow…), "partial" (Choose Apps), else
// "needed"; `waiting` once System Settings was opened for it, until it's
// allowed.
export function windowsCard(status, { waiting = false, skipped = false } = {}) {
  if (status === "allowed") return { kind: "allowed", waiting: false };
  if (skipped) return { kind: "skipped", waiting: false };
  return { kind: status === "partial" ? "partial" : "needed", waiting };
}

// What to do in System Settings, step by step, in the Mac's own words
// (System Settings' strings on macOS 27.3: "Override System Protections",
// "Choose Apps", OK, "Allow System & App Protection Override"). Before
// 27.3 it's one switch.
export function accessSteps(access, kind) {
  if (kind === "partial") {
    return [
      { title: "Remove Managr from the list", subtitle: "Select it, then click –" },
      { title: "Add it again", subtitle: "This time, click Override System Protections" },
    ];
  }
  if (!access.byHand) return [{ title: "Turn on Managr", subtitle: "Its switch, in the list of apps" }];
  return [
    { title: "Click +, then choose Managr", subtitle: "Under the list, in Recently Requested" },
    { title: "Click Override System Protections", subtitle: "Not Choose Apps, or the rail will miss windows" },
    { title: "Click OK on each, then Allow", subtitle: "It ends with your password or Touch ID" },
  ];
}

// The note under the steps.
export function accessNote(access, kind) {
  if (kind === "partial") return "Until then, Managr sees only the apps set to Always.";
  if (!access.byHand) return `In System Settings, it's called ${access.page}.`;
  return "macOS shows a stern warning. It's the same one for every app that manages windows.";
}

// Once allowed: what macOS 27.3 shows while Managr reads other apps.
export function allowedNote(access) {
  return access.byHand ? `macOS shows a Live Activity while Managr reads other apps. You can turn it off in ${access.page}.` : null;
}

// What Set Up Later and Not Now leave: window access skipped unless it's
// allowed now.
export function laterRecord(status) {
  return { later: true, windows: status === "allowed" ? null : "skipped" };
}

// The Dock choice as settings hold it, and what Finish writes for a
// choice: hide_dock true, cleared (null) for Keep when it was on, or
// nothing (undefined) when it's as chosen already.
export function dockOf(hideDock) {
  return hideDock === true ? "hide" : "keep";
}
export function dockWrite(choice, hideDock) {
  if (choice === "hide") return hideDock === true ? undefined : true;
  return hideDock === true ? null : undefined;
}

// Where the card sits: beside a side rail, its top at the rail's top;
// above a bottom rail, centred on it. `gap` apart, kept on the screen
// (`screen`: its visible part, when known). `rail` is the rail's frame and
// side, as the rail shares it.
export function cardFrame(rail, size, gap, screen) {
  if (!rail || !size) return null;
  const width = Math.round(size.width);
  const height = Math.round(size.height);
  let x;
  let y;
  if (rail.side === "bottom") {
    x = Math.round(rail.x + (rail.width - width) / 2);
    y = rail.y - gap - height;
  } else {
    x = rail.side === "right" ? rail.x - gap - width : rail.x + rail.width + gap;
    y = rail.y;
  }
  if (screen) {
    x = Math.max(screen.x, Math.min(x, screen.x + screen.width - width));
    y = Math.max(screen.y, Math.min(y, screen.y + screen.height - height));
  }
  return { x, y, width, height };
}
