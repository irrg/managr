// Preferences › Theme: the themes you can pick (Managr's own, those that
// ship, yours in ~/.config/managr/themes), each with its swatches and the
// one in use checked; a warning when pairs of its roles are hard to read
// (contrast.js); and its files.
import { section, row, button } from "managr/ui";
import { setTheme, duplicateTheme, revealThemes, themeProblem, themes } from "managr";
import { themeTitle, swatches } from "./prefs.js";
import { hardPairs, contrastWarning } from "./contrast.js";
import { pick, swatchRow, tinted, footnote } from "./parts.js";

// Picks a theme by name (settings.json's managr.theme): what went wrong,
// or null. The list is read again so the check moves at once.
export function chooseTheme(v, name) {
  const why = setTheme(name);
  v.themeNote = why ? { text: why, error: true } : null;
  v.themeList = themes() ?? v.themeList;
  return why;
}

export function themePage(v, t) {
  const list = v.themeList ?? [];
  const current = list.find((x) => x.current) ?? list[0];
  const warning = current ? contrastWarning(themeTitle(current.name), hardPairs(current)) : null;
  const trouble = themeProblem();
  const rows = list.map((th) =>
    row(themeTitle(th.name), null, {
      id: `theme-${th.name}`,
      icon: pick(t, th.current),
      subtitle: th.error ?? (th.file ?? th.description ?? ""),
      danger: Boolean(th.error),
      tall: true,
      action: swatchRow(t, swatches(th, t.dark)),
      onClick: th.current
        ? undefined
        : (_e, cx) => {
            chooseTheme(v, th.name);
            cx?.notify?.();
          },
    }),
  );
  if (warning) rows.push(row(warning.title, null, { id: "contrast-warning", icon: tinted(t, "triangle-alert", t.warning), subtitle: warning.detail }));
  return [
    trouble ? footnote(t, trouble, t.danger).id("theme-problem") : null,
    section({ heading: "Themes" }, ...rows),
    section(
      { heading: "Files" },
      row("Make your own", null, {
        subtitle: "Copies this theme to a file you can edit",
        action: button("Duplicate Theme", {
          id: "duplicate-theme",
          onClick: (_e, cx) => {
            const made = duplicateTheme() ?? {};
            v.themeNote = made.error ? { text: made.error, error: true } : made.name ? { text: `Made themes/${made.name}.json, and it's in use.` } : null;
            v.themeList = themes() ?? v.themeList;
            cx?.notify?.();
          },
        }),
      }),
      row("Theme files", null, { subtitle: "Changes show as soon as you save", action: button("Show in Finder", { id: "reveal-themes", onClick: () => revealThemes() }) }),
    ),
    v.themeNote ? footnote(t, v.themeNote.text, v.themeNote.error ? t.danger : t.muted).id("theme-note") : null,
  ].filter(Boolean);
}
