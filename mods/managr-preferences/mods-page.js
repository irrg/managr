// Preferences › Mods, and one mod's page. The list: mods that need a look
// (an `.error`, or a mod.json Managr can't use), those in each host (the
// rail…), those that open as an app, those shown nowhere, Managr's own; each row its icon, title, one line, switch and a
// chevron to its page. A mod's page: on or off, its settings as controls
// from its `settings` schema (lists and objects in the JSON editor, scoped
// to its block), what it uses next to why, and its files.
import { div, svg } from "gpui-kit";
import { h_flex, v_flex, Editor } from "gpui-base";
import { section, row, button, toggle, iconTile, permission, field, typeset, rearmGuard } from "managr/ui";
import { settings, hostedMods, setModEnabled, modList, showModLog, revealMod, copyMod, dropModCopy, setSetting, settingsProblem, openSystemSettings } from "managr";
import {
  hostHoldings,
  modGroups,
  tileColor,
  settingControls,
  optionWords,
  capabilityKey,
  capabilityTitle,
  showsRisk,
  permissionIcon,
  permissionState,
  canRemove,
  railKeep,
} from "./prefs.js";
import { chevron, ending, pick, footnote, tinted, riskTag } from "./parts.js";

// Code (settings.json) is set in a monospaced font, which the theme
// doesn't have.
const MONO = "Menlo";
// The settings editor is at least this many rows tall.
const EDITOR_ROWS = 8;

function modRow(v, t, m) {
  return row(m.title, null, {
    id: `mod-${m.name}`,
    icon: iconTile(m.icon, tileColor(m.name)),
    subtitle: m.description ?? "",
    tall: true,
    onClick: (_e, cx) => v.go("mod", cx, m.name),
    action: ending(
      t,
      m.fixed
        ? null
        : toggle(m.enabled, {
            guarded: true,
            id: `switch-${m.name}`,
            onChange: (on, cx) => {
              setModEnabled(m.name, on);
              v.mods = modList() ?? v.mods;
              cx?.notify?.();
            },
          }),
      chevron(t),
    ),
  });
}

// The hosts and what each holds now (prefs.js, hostHoldings).
function hostsNow(v) {
  let hosted = null;
  try {
    hosted = hostedMods() ?? null;
  } catch {
    hosted = null;
  }
  return hostHoldings(v.mods, hosted, (name) => settings(name));
}

export function modsPage(v, t) {
  const g = modGroups(v.mods, hostsNow(v));
  const problem = settingsProblem();
  return [
    problem ? footnote(t, `${problem}. Until it's fixed, every setting counts as unset; Managr won't write to it.`, t.danger).id("settings-problem") : null,
    g.look.length
      ? section(
          { heading: "Needs a look" },
          ...g.look.map((m) =>
            row(m.title, null, {
              id: `mod-${m.name}`,
              icon: iconTile(m.icon, tileColor(m.name)),
              subtitle: m.problem,
              danger: true,
              tall: true,
              onClick: (_e, cx) => v.go("mod", cx, m.name),
              action: ending(t, button("Show Log", { id: `log-${m.name}`, onClick: () => showModLog(m.name) }), chevron(t)),
            }),
          ),
        )
      : null,
    ...g.hosts.map((h) => section({ heading: h.heading }, ...h.mods.map((m) => modRow(v, t, m)))),
    g.app.length ? section({ heading: "Opens as an app" }, ...g.app.map((m) => modRow(v, t, m))) : null,
    g.nowhere.length ? section({ heading: "Not shown anywhere" }, ...g.nowhere.map((m) => modRow(v, t, m))) : null,
    g.managr.length ? section({ heading: "Part of Managr", note: "Always on." }, ...g.managr.map((m) => modRow(v, t, m))) : null,
    section(
      { heading: "Your own" },
      row("New Mod with AI…", null, { id: "new-mod-ai", icon: iconTile("sparkles", "orange"), tall: true, action: chevron(t), onClick: (_e, cx) => v.go("ai", cx) }),
      row("Your mods folder", null, { id: "reveal-mods", icon: iconTile("folder", "gray"), tall: true, action: button("Show in Finder", { id: "reveal-mods-button", onClick: () => revealMod() }) }),
    ),
  ].filter(Boolean);
}

// The page's title and line for one mod.
export function modHead(v) {
  const m = v.mods.find((x) => x.name === v.mod);
  return { title: m?.title ?? v.mod ?? "Mod", line: m?.description ?? m?.notes?.[0] ?? "" };
}

// One setting as a row (a switch) or a field (a number or text).
function controlRow(v, t, c, labels) {
  const waiting = c.disabled ? `Only once ${labels[c.needs] ?? c.needs} is on` : null;
  if (c.kind === "toggle") {
    return row(c.label, null, {
      subtitle: waiting ?? c.note ?? undefined,
      disabled: c.disabled,
      action: toggle(c.value === true, { id: `set-${c.key}`, disabled: c.disabled, onChange: (on, cx) => v.setModValue(c.key, on, cx) }),
    });
  }
  const input = v.inputs.get(c.key);
  if (!input) return null;
  const label = c.unit ? `${c.label} (${c.unit})` : c.label;
  return div()
    .id(`set-${c.key}`)
    .px(t.component.row.paddingX)
    .py(t.space["4"])
    .child(field(input, { label, message: waiting ?? c.note ?? undefined, error: v.fieldErrors[c.key] ?? undefined, disabled: c.disabled }));
}

// A capability the mod declares, next to why: Managr's permission for it
// when macOS asks for one, else a row saying what it's for. A high-risk
// one of a mod you added has a quiet badge by its title (showsRisk); a
// built-in's never do.
function accessRow(v, t, m, cap) {
  const key = capabilityKey(cap.name);
  const title = capabilityTitle(cap.name);
  const id = `access-${cap.name.replace(/[^A-Za-z0-9]+/g, "-")}`;
  const tag = showsRisk(m, cap) ? riskTag().id(`${id}-risk`) : undefined;
  const builtIn = m.builtIn && !m.yours;
  if (key) {
    // Built-ins use Managr's permissions; a mod of yours, its helper's.
    const helper = (v.perms?.helpers ?? []).find((g) => g.mod === m.name);
    const p = helper ? helper.permissions.find((x) => x.title === title || x.key === key) : (v.perms?.managr ?? []).find((x) => x.key === key);
    const state = p ? permissionState(p) : "later";
    return permission(title, {
      id,
      ...permissionIcon(key),
      why: cap.why ?? "No reason given, so Managr refuses it.",
      state: state === "partial" || state === "needed" ? "denied" : state,
      onSettings: () => p?.settingsUrl && openSystemSettings(p.settingsUrl),
      tag,
    });
  }
  // A missing why is a real problem on a mod you added (Managr refuses it).
  return row(title, null, { id, icon: iconTile("lock", "gray"), subtitle: cap.why ?? "No reason given, so Managr refuses it.", danger: !cap.why && !builtIn, tag });
}

export function modPage(v, t) {
  const m = v.mods.find((x) => x.name === v.mod);
  if (!m) return [section(row("This mod isn't installed any more", null, { muted: true }))];
  const d = v.detail ?? { schema: {}, values: {}, capabilities: [] };
  const controls = settingControls(d.schema, d.values);
  const labels = Object.fromEntries(controls.map((c) => [c.key, c.label]));
  const simple = controls.filter((c) => c.kind === "toggle" || c.kind === "number" || c.kind === "text");
  const choices = controls.filter((c) => c.kind === "choice");
  const editing = controls.filter((c) => c.kind === "editor");
  const hosts = hostsNow(v);
  // The first host that holds it, as the Mods page groups it.
  const shownIn = hosts.find((h) => h.holds.includes(m.name));
  // A host's own page: what it holds, by title.
  const holds = hosts.find((h) => h.name === m.name)?.holds.map((n) => v.mods.find((x) => x.name === n)?.title ?? n) ?? [];
  // Keep in Rail, for a launchable mod that's on (its app exists then).
  const keep = m.launch && m.enabled ? railKeep(settings("rail").sections, settings("windows").pinned, m.app) : null;
  const out = [];
  if (!m.fixed) {
    out.push(
      section(
        row(shownIn ? `Show in ${shownIn.place}` : "On", null, {
          action: toggle(m.enabled, {
            guarded: true,
            id: "mod-enabled",
            onChange: (on, cx) => {
              setModEnabled(m.name, on);
              v.mods = modList() ?? v.mods;
              cx?.notify?.();
            },
          }),
        }),
      ),
    );
  }
  if (m.problem) {
    out.push(
      section(
        { heading: "Needs a look" },
        row("It stopped", null, { icon: tinted(t, "triangle-alert", t.danger), subtitle: m.problem, danger: true, action: button("Show Log", { id: "mod-log", onClick: () => showModLog(m.name) }) }),
      ),
    );
  }
  if (simple.length) out.push(section({ heading: "Settings" }, ...simple.map((c) => controlRow(v, t, c, labels))));
  for (const c of choices) {
    const waiting = c.disabled ? `Only once ${labels[c.needs] ?? c.needs} is on.` : undefined;
    out.push(
      section(
        { heading: c.label, note: waiting ?? (c.note ? `${c.note}.`.replace(/\.\.$/, ".") : undefined) },
        ...c.options.map((o) =>
          row(optionWords(o), null, {
            id: `set-${c.key}-${o}`,
            icon: pick(t, o === c.value),
            disabled: c.disabled,
            onClick: o === c.value ? undefined : (_e, cx) => v.setModValue(c.key, o, cx),
          }),
        ),
      ),
    );
  }
  if (editing.length) out.push(...editorPart(v, t, m, editing));
  if (d.capabilities.length) {
    out.push(section({ heading: "Access" }, ...d.capabilities.map((cap) => accessRow(v, t, m, cap))));
  }
  out.push(...filesPart(v, t, m, keep));
  if (holds.length) out.push(footnote(t, `Holds other mods: ${holds.join(", ")}`, t.dim).id("mod-holds"));
  if (m.notes?.length) out.push(footnote(t, m.notes.join(" · "), t.dim).id("mod-notes"));
  return out;
}

// Lists and objects: the mod's block of settings.json in the JSON editor.
function editorPart(v, t, m, editing) {
  const note = v.note?.saved
    ? footnote(t, "Saved. Changes apply within a second.", t.fg)
    : v.note?.error
      ? footnote(t, v.note.error, t.danger)
      : footnote(t, `"${m.name}" in ~/.config/managr/settings.json. Uncomment a setting to change it; your comments are kept.`, t.dim);
  return [
    section(
      { heading: "More settings", note: `${editing.map((c) => c.label).join(", ")}: edited as text.` },
      div()
        .id("settings-editor")
        .min_h(t.component.row.height * EDITOR_ROWS)
        .mx(t.component.row.paddingX)
        .my(t.space["2"])
        .rounded(t.radius.md)
        .border(t.component.line.width)
        .border_color(t.border)
        .overflow_hidden()
        .child(Editor.new(v.editor).font_family(MONO).text_size(t.type.footnote.size).size_full()),
    ),
    h_flex()
      .gap(t.component.button.gap)
      .items_center()
      .child(div().flex_1().min_w(0).child(note))
      .child(button("Revert", { id: "settings-revert", onClick: (_e, cx) => (v.revert(), cx?.notify?.()) }))
      .child(button("Save", { id: "settings-save", onClick: (_e, cx) => (v.save(), cx?.notify?.()) })),
  ];
}

// A mod's files: Edit a Copy, Use Built-in, Show in Finder, Keep in Rail,
// Remove (asked first).
function filesPart(v, t, m, keep) {
  const act = (fn) => (_e, cx) => {
    fn();
    cx?.notify?.();
  };
  const rows = [];
  if (m.builtIn && !m.yours && !m.fixed) {
    rows.push(
      row("Make it yours", null, {
        subtitle: "Copies it to your mods folder, and your copy is used",
        action: button("Edit a Copy", {
          id: "copy-mod",
          onClick: act(() => {
            const why = copyMod(m.name);
            v.modNote = why ?? null;
            v.mods = modList() ?? v.mods;
          }),
        }),
      }),
    );
  }
  if (m.yours) rows.push(row("Its folder", null, { subtitle: "In your mods folder", action: button("Show in Finder", { id: "show-mod", onClick: () => revealMod(m.name) }) }));
  if (m.builtIn && m.yours) {
    rows.push(
      row("Go back to the built-in", null, {
        subtitle: "Your copy is moved to the Trash",
        action: button("Use Built-in", {
          id: "drop-mod",
          onClick: act(() => {
            const why = dropModCopy(m.name);
            v.modNote = why ?? null;
            v.mods = modList() ?? v.mods;
          }),
        }),
      }),
    );
  }
  if (keep) {
    rows.push(
      row(keep.id === "remove" ? "Its app is in the rail" : "Its app", null, {
        subtitle: "Opens it as a window of its own",
        action: button(keep.id === "remove" ? "Remove from Rail" : "Keep in Rail", {
          id: "keep-mod",
          onClick: act(() => {
            try {
              setSetting(keep.edit.key, keep.edit.value, keep.edit.block);
              v.modNote = null;
            } catch (e) {
              v.modNote = String(e?.message ?? e);
            }
          }),
        }),
      }),
    );
  }
  if (canRemove(m)) {
    rows.push(
      v.removing === m.name
        ? row(`Move ${m.name} to the Trash?`, null, {
            id: "remove-confirm",
            subtitle: "Its helper apps go too, and it leaves the rail",
            action: ending(
              t,
              button("Cancel", { id: "remove-cancel", onClick: act(() => (v.removing = null)) }),
              button("Move to Trash", { id: "remove-ok", kind: "destructive", guarded: true, confirm: "Remove Mod", onClick: act(() => v.remove(m.name)) }),
            ),
          })
        : row("Remove", null, { subtitle: "Moves it to the Trash, with its helper apps", action: button("Remove…", { id: "remove-mod", onClick: act(() => ((v.removing = m.name), rearmGuard())) }) }),
    );
  }
  const out = [];
  if (rows.length) out.push(section({ heading: "Files" }, ...rows));
  if (v.modNote) out.push(footnote(t, v.modNote, t.danger).id("mod-error"));
  return out;
}
