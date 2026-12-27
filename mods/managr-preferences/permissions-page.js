// Preferences › Permissions: window access for the rail (MAN-4's check:
// allowed, only some apps, or not, with the page's name on this macOS);
// what built-in mods use, each with why and who uses it; the helpers of
// mods you added; helper apps no mod uses; and Reset…, which clears what
// macOS remembers about Managr's own permissions after asking, then asks
// again (setup's Windows step; the rest when a mod next needs them).
import { div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { section, row, button, iconTile, permission, typeset, rearmGuard } from "managr/ui";
import { openSystemSettings, openSetup, relaunchManagr, deleteHelper, resetPermissions } from "managr";
import { permissionIcon, permissionState, permissionWhy, capabilityLine, NO_PERMISSIONS } from "./prefs.js";
import { ending, footnote, riskTag } from "./parts.js";

const slug = (s) =>
  String(s)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

// One of Managr's permissions as a row.
function permissionRow(v, t, p, why) {
  const id = `perm-${slug(p.key ?? p.title)}`;
  const state = permissionState(p);
  const look = permissionIcon(p.key);
  if (state === "partial") {
    // Window access for some apps only (Choose Apps on 27.3): setup's
    // Windows step says how to add Managr again.
    return row(p.title, null, {
      id,
      icon: iconTile(look.icon, look.color),
      subtitle: why,
      action: ending(t, typeset(div(), t.type.footnote).text_color(t.warning).child("Only some apps"), button("Fix…", { id: `${id}-fix`, guarded: true, onClick: () => openSetup("windows") })),
    });
  }
  return permission(p.title, {
    id,
    ...look,
    why,
    state,
    // Window access is asked for by setup's Windows step (its steps, the
    // prompt, waiting for macOS); everything else on its System Settings
    // page.
    guarded: true,
    onAllow: () => openSetup("windows"),
    onSettings: () => openSystemSettings(p.settingsUrl),
  });
}

// Reset…: the row, or, once clicked, what it does and the button that
// does it (a destructive one: it acts on its second click).
function resetPart(v, t) {
  const rows = [];
  if (v.resetting) {
    rows.push(
      row("Reset Managr's permissions?", null, {
        id: "reset-confirm",
        subtitle: "macOS forgets everything it allowed Managr: window access, Screen Recording, Calendars, Automation and the rest",
        action: ending(
          t,
          button("Cancel", {
            id: "reset-cancel",
            onClick: (_e, cx) => {
              v.resetting = false;
              cx?.notify?.();
            },
          }),
          button("Reset", { id: "reset-ok", kind: "destructive", guarded: true, confirm: "Reset Permissions", onClick: (_e, cx) => v.reset(cx) }),
        ),
      }),
    );
  } else {
    rows.push(
      row("Reset permissions", null, {
        subtitle: "If something is allowed but still doesn't work",
        action: button("Reset…", {
          id: "reset",
          onClick: (_e, cx) => {
            v.resetting = true;
            v.resetNote = null;
            rearmGuard();
            cx?.notify?.();
          },
        }),
      }),
    );
  }
  const note = v.resetting
    ? "Then Managr asks again: window access right away, the others when a mod next needs them. Location stays as it is."
    : v.resetNote?.text;
  return [section({ heading: "Trouble?" }, ...rows), note ? footnote(t, note, v.resetNote?.error ? t.danger : t.muted).id("reset-note") : null];
}

// Under a mod of yours: the helper it asks macOS through, if it has one
// yet; else that Managr refuses all it doesn't declare.
export function helperNote(g) {
  if (!g.app) return "Uses only what it declares here. Managr refuses anything else.";
  return g.running ? `Asks under its own name, ${g.app}.` : `Asks under its own name, ${g.app}. Not running now: what it's allowed shows once it next asks.`;
}

export function permissionsPage(v, t) {
  const { managr = [], helpers = [], unused = [] } = v.perms ?? NO_PERMISSIONS;
  const rail = managr.filter((p) => p.key === "accessibility");
  const optional = managr.filter((p) => p.key !== "accessibility");
  const relaunch = managr.some((p) => p.needsRelaunch);
  const page = v.access?.page;
  return [
    relaunch
      ? section(
          row("Relaunch Managr to use it", null, {
            id: "relaunch-row",
            subtitle: "Something was allowed since Managr started",
            action: button("Relaunch Managr", { id: "relaunch", onClick: () => relaunchManagr() }),
          }),
        )
      : null,
    rail.length ? section({ heading: "For the rail", note: page ? `macOS calls this ${page}.` : undefined }, ...rail.map((p) => permissionRow(v, t, p, p.why))) : null,
    optional.length ? section({ heading: "Optional, for mods" }, ...optional.map((p) => permissionRow(v, t, p, permissionWhy(p)))) : null,
    ...helpers.map((g) =>
      section(
        { heading: g.title, note: helperNote(g) },
        ...g.capabilities.map((c) => {
          // Helpers are mods you added: a high-risk one has a quiet badge.
          const line = capabilityLine(c);
          return row(c.name, null, { subtitle: c.why ?? "No reason given, so Managr refuses it", danger: !c.why, tag: line.broad ? riskTag() : undefined });
        }),
        ...g.permissions.map((p) => permissionRow(v, t, { ...p, key: p.key ?? p.title }, p.why)),
      ),
    ),
    unused.length
      ? section(
          { heading: "No longer used", note: "In System Settings › Privacy & Security, remove their entries first; then delete the helper." },
          ...unused.map((app) =>
            row(app, null, {
              action: button("Delete Helper", {
                guarded: true,
                id: `delete-${slug(app)}`,
                kind: "destructive",
                confirm: "Move to Trash",
                onClick: (_e, cx) => {
                  v.helperError = deleteHelper(app);
                  v.refreshPermissions(cx);
                  cx?.notify?.();
                },
              }),
            }),
          ),
        )
      : null,
    v.helperError ? footnote(t, v.helperError, t.danger) : null,
    ...resetPart(v, t),
  ].filter(Boolean);
}
