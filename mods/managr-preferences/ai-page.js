// Preferences › Write Mods with AI: set up a coding agent once (the
// Agent Skill, the managr command), then describe a mod: Managr makes its
// folder and copies a prompt for your agent. Nothing is installed or made
// until you click.
import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { section, row, button, iconButton, toggle, field, typeset } from "managr/ui";
import { revealMod, openInTerminal } from "managr";
import { skillView, cliView } from "./prefs.js";
import { ending, footnote } from "./parts.js";

// What turning shots on lets agents see, in one line, and how the
// installs turn it on.
export const SHOTS_LINE = "managr shot sees what Managr shows: events, tab titles";
export const SHOTS_NOTE = "Installing the skill or the command turns pictures on (updating doesn't). Anything running as you can then take one.";

// "Installed", with its check, in t.done.
function done(t, text) {
  return typeset(h_flex(), t.type.footnote)
    .flex_none()
    .items_center()
    .gap(t.space["2"])
    .text_color(t.done)
    .child(svg("icons/check.svg").size(t.component.icon.smallSize).text_color(t.done))
    .child(text);
}

// One step's row: its buttons, or the word for done.
function setupRow(v, t, which, title, subtitle, view, finished) {
  const buttons = view.buttons.map((b) => button(b.label, { id: b.id, guarded: true, onClick: (_e, cx) => (v.setupAction(which, b.action, cx), cx?.notify?.()) }));
  return row(title, null, {
    id: `ai-${which}`,
    subtitle,
    tall: true,
    action: finished ? done(t, which === "skill" ? "Installed" : "Added") : buttons.length ? ending(t, ...buttons) : null,
  });
}

export function aiPage(v, t) {
  const skill = skillView(v.skill, v.confirming === "skill");
  const cli = cliView(v.cli, v.confirming === "cli");
  const skillDone = v.skill?.state === "current" || v.skill?.state === "newer";
  const cliDone = v.cli?.state === "current";
  // What a step says beyond "done" or its button, under the group.
  const notes = [
    !skillDone && v.skill?.state !== "missing" ? skill : null,
    !cliDone && v.cli?.state !== "missing" ? cli : null,
    v.aiError.skill ? { text: v.aiError.skill, tone: "alert" } : null,
    v.aiError.cli ? { text: v.aiError.cli, tone: "alert" } : null,
    v.aiError.shots ? { text: v.aiError.shots, tone: "alert" } : null,
  ].filter((n) => n && n.text && n.text !== "Looking…");
  const made = v.made;
  return [
    section(
      { heading: "Set up once" },
      setupRow(v, t, "skill", "Agent skill", "Teaches your agent the mod API and these design rules", skill, skillDone),
      setupRow(v, t, "cli", "managr command", "Lets your agent run, reload and check a mod", cli, cliDone),
      row("Let agents take pictures", null, {
        id: "ai-shots",
        subtitle: SHOTS_LINE,
        tall: true,
        action: toggle(v.shots === true, { id: "allow-shots", guarded: true, label: "Let agents take pictures", onChange: (on, cx) => v.setShots(on, cx) }),
      }),
    ),
    footnote(t, SHOTS_NOTE, t.muted),
    ...notes.map((n) => footnote(t, n.text, n.tone === "alert" ? t.danger : t.muted)),
    cli.pathHelp
      ? section(
          { note: cli.pathHelp.text },
          row(cli.pathHelp.line, null, { id: "path-line", action: iconButton("copy", { id: "copy-path-line", label: "Copy", onClick: (_e, cx) => cx.write_to_clipboard(cli.pathHelp.line) }) }),
        )
      : null,
    section(
      { heading: "New mod" },
      v_flex()
        .id("ai-new")
        .px(t.component.row.paddingX)
        .py(t.space["4"])
        .gap(t.space["4"])
        .child(
          field(v.idea, {
            label: "What should it do?",
            message: "Creates the mod's folder and copies a prompt for your agent.",
            error: v.newError ?? undefined,
          }),
        )
        .child(h_flex().justify_end().child(button("New Mod", { id: "new-mod-create", kind: "primary", large: true, onClick: (_e, cx) => (v.createMod(cx), cx?.notify?.()) }))),
    ),
    made
      ? section(
          { note: "A mod only gets the capabilities it declares in its mod.json, each with a reason; Permissions shows them." },
          row(`Made ${made.name}`, null, {
            id: "new-mod-made",
            subtitle: `${made.path}. The prompt is on the clipboard: paste it into your agent.`,
            action: ending(
              t,
              button("Show in Finder", { id: "new-mod-finder", onClick: () => revealMod(made.name) }),
              button("Open in Terminal", { id: "new-mod-terminal", onClick: () => openInTerminal(made.name) }),
            ),
          }),
          row("Copy the prompt again", null, { action: iconButton("copy", { id: "new-mod-copy", label: "Copy Prompt", onClick: (_e, cx) => cx.write_to_clipboard(made.prompt) }) }),
        )
      : null,
  ].filter(Boolean);
}
