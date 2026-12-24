// Managr Preferences: Mods and Permissions, as a tile (its own app in
// ⌘-Tab). Mods lists every installed mod with its switch and, beside it,
// the selected mod's block of settings.json in a JSON editor (the settings
// it accepts described, unset ones commented out). Permissions shows
// Managr's (not this app's), by permission with the built-in mods using
// each, then the helper apps of mods you added.
// Mods › New Mod with AI… sets up a coding agent (the Claude Code skill,
// the managr command) and starts a mod of yours for it, each only on a click.
// Managr always loads the built-in copy of this mod, so a broken mod of
// yours can't lock you out of the place you'd fix it.
import { View, div, svg } from "gpui-kit";
import { button, toggle } from "managr/ui";
import { v_flex, h_flex, Editor, EditorState, Input, InputState } from "gpui-base";
import {
  theme,
  props,
  modList,
  setModEnabled,
  modSettings,
  saveModSettings,
  checkSettings,
  settingsChanged,
  settingsProblem,
  themeProblem,
  copyMod,
  dropModCopy,
  removeMod,
  revealMod,
  permissions,
  openSystemSettings,
  relaunchManagr,
  deleteHelper,
  skillStatus,
  installSkill,
  cliStatus,
  installCli,
  newMod,
  openInTerminal,
  settings,
  setSetting,
  openSetup,
  preferencesPage,
} from "managr";
import { pickSelected, statusLook, permissionAction, usedBy, capabilityLine, NO_PERMISSIONS, validModName, skillView, cliView, canRemove, railKeep } from "./prefs.js";

const SECTIONS = [
  { id: "mods", title: "Mods", icon: "blocks" },
  { id: "permissions", title: "Permissions", icon: "shield-check" },
];

// The window's size the first time it opens (after that, the window's).
// Code (settings.json, a shell line) is set in a monospaced font, which the
// theme doesn't have.
const MONO = "Menlo";
// The settings editor is at least this many rows tall.
const EDITOR_ROWS = 8;
const WIDTH = 980;
const HEIGHT = 860;

export default class Preferences extends View {
  init(_props, cx) {
    this.section = "mods";
    this.mods = modList();
    this.selected = pickSelected(this.mods, "rail");
    this.perms = NO_PERMISSIONS;
    this.refreshPermissions(cx);
    // The editor, and which mod's block it holds: the text it was loaded
    // with (edits show as unsaved), settings.json's change time then, and
    // unsaved edits to other mods kept while you look elsewhere.
    this.editor = EditorState.new({ language: "json", value: "", line_numbers: true, folding: true });
    this.editor.on("change", (_e, cx) => {
      // Saving anyway is for the Save right after a refusal, not after
      // more typing.
      this.force = false;
      // Back to the file's text (a load, after a save, or edits undone):
      // a "Saved" note stays, an error goes (but what the mod won't use as
      // saved, which checkSettings says of the file's text too).
      if (this.editor.value() === this.loaded) {
        if (this.note?.error) {
          const kept = checkSettings(this.loaded, this.editing);
          this.note = kept ? { error: kept } : null;
        }
        cx.notify();
        return;
      }
      const problem = checkSettings(this.editor.value(), this.editing);
      this.note = problem ? { error: problem } : null;
      cx.notify();
    });
    this.editing = null;
    this.loaded = "";
    this.loadedAt = 0;
    this.drafts = {};
    this.note = null;
    // The mod Remove is asking about (null: not asking).
    this.removing = null;
    this.load(this.selected);
    // New Mod with AI…: shown in place of a mod's settings. The skill's and
    // the command's state (null until asked), which of them asks whether to
    // replace what's there, what went wrong, and the mod just made.
    this.ai = false;
    this.skill = null;
    this.cli = null;
    this.confirming = null;
    this.aiError = {};
    this.made = null;
    this.newError = null;
    this.modName = InputState.new({ placeholder: "world-clock" });
    this.modName.on("submit", (_e, cx) => {
      this.createMod(cx);
      cx.notify();
    });
    // Opened at a page (setup's Write a Mod with AI…): that page.
    this.openAt(preferencesPage(), cx);
    // Each second: the mods (a switch flipped elsewhere), and the block if
    // settings.json changed under it; Managr's permissions every two; a
    // page asked for while open.
    let tick = 0;
    cx.timer.every(1000, (cx) => {
      tick += 1;
      if (this.openAt(preferencesPage(), cx)) cx.notify();
      // Drawn again only when something changed.
      let changed = false;
      const mods = modList();
      if (JSON.stringify(mods) !== JSON.stringify(this.mods)) {
        this.mods = mods;
        changed = true;
      }
      const at = settingsChanged();
      if (at !== this.loadedAt) {
        changed = true;
        this.loadedAt = at;
        // Unsaved edits keep what they started from: Save checks it, so a
        // change made meanwhile isn't overwritten without asking.
        if (this.dirty()) {
          if (modSettings(this.editing) !== this.loaded) this.note = { error: "This block changed while you were editing. Save checks before writing; Revert shows the file's." };
        } else {
          this.loaded = modSettings(this.editing);
          this.editor.set_value(this.loaded);
          this.force = false;
        }
      }
      if (this.section === "permissions" && tick % 2 === 0) this.refreshPermissions(cx);
      if (changed) cx.notify();
    });
  }

  // Shows the page Managr was asked to open Preferences at: "ai", Mods ›
  // New Mod with AI…. True if it moved.
  openAt(page, cx) {
    if (page !== "ai") return false;
    this.section = "mods";
    this.ai = true;
    this.refreshAI(cx);
    return true;
  }

  // Managr's and the mods' helpers' permissions (asked off the UI
  // thread), drawn again when they changed.
  refreshPermissions(cx) {
    // One at a time: a slow helper mustn't pile up checks, or let an older
    // answer land after a newer one.
    if (this.asking) return;
    this.asking = true;
    cx.spawn(async (cx) => {
      const perms = await permissions().catch(() => this.perms);
      this.asking = false;
      if (JSON.stringify(perms) === JSON.stringify(this.perms)) return;
      this.perms = perms;
      cx.notify();
    });
  }

  dirty() {
    return this.editing !== null && this.editor.value() !== this.loaded;
  }

  // Puts a mod's block in the editor, keeping unsaved edits to the one it
  // held as a draft.
  load(name) {
    if (this.editing !== null && this.dirty()) this.drafts[this.editing] = this.editor.value();
    const saved = modSettings(name);
    const text = this.drafts[name] ?? saved;
    delete this.drafts[name];
    this.editor.set_value(text);
    this.loaded = saved;
    this.loadedAt = settingsChanged();
    this.editing = name;
    this.force = false;
    const problem = checkSettings(text, name ?? this.editing);
    this.note = problem ? { error: problem } : null;
  }

  // Remove, once asked: the mod goes, and the list shows what's left.
  remove(name) {
    this.removing = null;
    const why = removeMod(name);
    this.mods = modList();
    if (!this.mods.some((x) => x.name === name)) {
      delete this.drafts[name];
      this.editing = null;
      this.selected = pickSelected(this.mods, "rail");
      this.load(this.selected);
    }
    if (why) this.note = { error: why };
  }

  save() {
    const text = this.editor.value();
    // The first Save checks the block didn't change under you; after it
    // said so, the next Save keeps yours.
    const problem = this.force ? saveModSettings(this.editing, text) : saveModSettings(this.editing, text, this.loaded);
    this.force = false;
    if (problem) {
      this.note = { error: problem };
      this.force = problem.startsWith("This block changed");
      return;
    }
    // What the file has now, as this editor shows it (descriptions and
    // unset settings added): the next Save checks against that.
    this.loaded = modSettings(this.editing);
    this.editor.set_value(this.loaded);
    this.loadedAt = settingsChanged();
    delete this.drafts[this.editing];
    // Saved, but said if the mod won't use some of it (the rail's sections).
    const unused = checkSettings(this.loaded, this.editing);
    this.note = unused ? { error: unused } : { saved: true };
  }

  revert() {
    this.force = false;
    delete this.drafts[this.editing];
    this.loaded = modSettings(this.editing);
    this.editor.set_value(this.loaded);
    this.loadedAt = settingsChanged();
    this.note = null;
  }

  // A quiet button (managr/ui's) that runs and redraws.
  button(id, label, t, run) {
    return button(label, {
      id,
      onClick: (_e, cx) => {
        cx.stop_propagation();
        run(cx);
        cx.notify();
      },
    });
  }

  // A switch (managr/ui's toggle) that flips and redraws.
  toggle(id, on, t, flip) {
    return toggle(on, {
      id,
      onChange: (_on, cx) => {
        cx?.stop_propagation?.();
        flip();
        cx?.notify?.();
      },
    });
  }

  sidebar(t) {
    return v_flex()
      .w(t.component.tile.sidebarWidth)
      .h_full()
      .flex_none()
      .gap(t.space["1"])
      .px(t.space["4"])
      .pt(t.space["6"])
      .bg(t.rail)
      .border_r(t.component.line.width)
      .border_color(t.border)
      .children(
        SECTIONS.map((s) =>
          h_flex()
            .id(`section-${s.id}`)
            .min_h(t.component.row.height)
            .px(t.space["4"])
            .gap(t.space["4"])
            .items_center()
            .rounded(t.radius.md)
            .text_size(t.type.body.size)
            .text_color(s.id === this.section ? t.fg : t.muted)
            .when(s.id === this.section, (el) => el.bg(t.selected))
            .hover((st) => st.bg(t.hover))
            .on_click((_e, cx) => {
              this.section = s.id;
              if (s.id === "permissions") this.refreshPermissions(cx);
              cx.notify();
            })
            .child(svg(`icons/${s.icon}.svg`).size(t.component.icon.size).text_color(s.id === this.section ? t.fg : t.muted))
            .child(s.title),
        ),
      );
  }

  modList(t) {
    return v_flex()
      .id("mod-list")
      .w(t.component.menu.width)
      .h_full()
      .flex_none()
      .gap(t.space["1"])
      .pr(t.space["6"])
      .border_r(t.component.line.width)
      .border_color(t.border)
      .overflow_y_scroll()
      .children(
        this.mods.map((m) =>
          h_flex()
            .id(`mod-${m.name}`)
            .min_h(t.component.row.actionHeight)
            .px(t.space["4"])
            .gap(t.space["4"])
            .items_center()
            .rounded(t.radius.md)
            .when(m.name === this.selected && !this.ai, (el) => el.bg(t.selected))
            .hover((st) => st.bg(t.hover))
            .on_click((_e, cx) => {
              this.selected = m.name;
              this.ai = false;
              this.removing = null;
              this.load(m.name);
              cx.notify();
            })
            .child(svg(`icons/${m.icon}.svg`).size(t.component.icon.size).text_color(m.enabled ? t.fg : t.dim))
            .child(div().flex_1().min_w(0).truncate().text_size(t.type.body.size).text_color(m.enabled ? t.fg : t.muted).child(m.title))
            // Managr's own (hosts, the windows service, this) are always on.
            .when(!m.fixed, (el) =>
              el.child(
                this.toggle(`switch-${m.name}`, m.enabled, t, () => {
                  setModEnabled(m.name, !m.enabled);
                  this.mods = modList();
                }),
              ),
            ),
        ),
      )
      .child(
        h_flex()
          .id("new-mod-ai")
          .mt(t.space["6"])
          .min_h(t.component.row.height)
          .px(t.space["4"])
          .gap(t.space["4"])
          .items_center()
          .rounded(t.radius.md)
          .text_size(t.type.body.size)
          .text_color(this.ai ? t.fg : t.muted)
          .when(this.ai, (el) => el.bg(t.selected))
          .hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => {
            this.ai = true;
            this.refreshAI(cx);
            cx.notify();
          })
          .child(svg("icons/wand-sparkles.svg").size(t.component.icon.size).text_color(this.ai ? t.fg : t.muted))
          .child("New Mod with AI…"),
      )
      .child(
        div()
          .id("reveal-mods")
          .mt(t.space["4"])
          .px(t.space["4"])
          .text_size(t.type.footnote.size)
          .text_color(t.muted)
          .hover((s) => s.text_color(t.fg))
          .on_click(() => revealMod())
          .child("Open the mods folder ›"),
      );
  }

  modDetail(t) {
    const m = this.mods.find((x) => x.name === this.selected);
    if (!m) return div();
    const problem = settingsProblem();
    const themeTrouble = themeProblem();
    // Keep in Rail, for a launchable mod that's on (its app exists then).
    const keep = m.launch && m.enabled ? railKeep(settings("rail").sections, settings("windows").pinned, m.app) : null;
    const note = this.note?.saved
      ? div().text_size(t.type.footnote.size).text_color(t.fg).child("Saved. Changes apply within a second.")
      : this.note?.error
        ? div().text_size(t.type.footnote.size).text_color(t.danger).child(this.note.error)
        : div().text_size(t.type.footnote.size).text_color(t.dim).child(`"${m.name}" in ~/.config/managr/settings.json. Uncomment a setting to change it; your comments are kept.`);
    return v_flex()
      .flex_1()
      .min_w(0)
      .h_full()
      .gap(t.space["4"])
      .pl(t.space["8"])
      .when(Boolean(problem), (el) =>
        el.child(
          div()
            .p(t.space["4"])
            .rounded(t.radius.md)
            .bg(t.tile)
            .text_size(t.type.footnote.size)
            .text_color(t.danger)
            .child(`${problem}. Until it's fixed, every setting counts as unset; Managr won't write to it.`),
        ),
      )
      // The theme you picked can't be used (it says why, and that Managr's
      // own is used meanwhile).
      .when(Boolean(themeTrouble), (el) =>
        el.child(div().id("theme-problem").p(t.space["4"]).rounded(t.radius.md).bg(t.tile).text_size(t.type.footnote.size).text_color(t.danger).child(themeTrouble)),
      )
      .child(div().text_size(t.type.title.size).font_weight(t.type.headline.weight).text_color(t.fg).child(m.title))
      .child(
        h_flex()
          .gap(t.space["4"])
          .items_center()
          .child(div().flex_1().min_w(0).text_size(t.type.footnote.size).text_color(t.muted).child(m.notes.join(" · ")))
          // A built-in mod is worked on as your copy: made on request,
          // dropped to go back to the built-in.
          .when(m.builtIn && !m.yours && !m.fixed, (el) =>
            el.child(
              this.button("copy-mod", "Edit a Copy", t, () => {
                const why = copyMod(m.name);
                this.note = why ? { error: why } : null;
                this.mods = modList();
              }),
            ),
          )
          // A launchable mod's app (in ~/Applications/Managr) kept in the
          // rail like any app, as the app menu's Keep in Rail does.
          .when(Boolean(keep), (el) =>
            el.child(
              this.button("keep-mod", keep?.id === "remove" ? "Remove from Rail" : "Keep in Rail", t, () => {
                try {
                  setSetting(keep.edit.key, keep.edit.value, keep.edit.block);
                  this.note = null;
                } catch (e) {
                  this.note = { error: String(e?.message ?? e) };
                }
              }),
            ),
          )
          // Setup's card again (MAN-30 gives it a page of its own).
          .when(m.name === "rail", (el) => el.child(this.button("open-setup", "Open Setup…", t, () => openSetup())))
          .when(m.yours, (el) => el.child(this.button("show-mod", "Show in Finder", t, () => revealMod(m.name))))
          .when(m.builtIn && m.yours, (el) =>
            el.child(
              this.button("drop-mod", "Use Built-in", t, () => {
                const why = dropModCopy(m.name);
                this.note = why ? { error: why } : null;
                this.mods = modList();
              }),
            ),
          )
          // A mod you made goes to the Trash, asked once first.
          .when(canRemove(m) && this.removing !== m.name, (el) =>
            el.child(
              this.button("remove-mod", "Remove", t, () => {
                this.removing = m.name;
              }),
            ),
          ),
      )
      .when(canRemove(m) && this.removing === m.name, (el) =>
        el.child(
          h_flex()
            .id("remove-confirm")
            .gap(t.space["4"])
            .items_center()
            .p(t.space["4"])
            .rounded(t.radius.md)
            .bg(t.tile)
            .child(
              div()
                .flex_1()
                .min_w(0)
                .text_size(t.type.footnote.size)
                .text_color(t.fg)
                .child(`Move ${m.name} to the Trash? Its helper apps go too, and it leaves the rail.`),
            )
            .child(
              this.button("remove-cancel", "Cancel", t, () => {
                this.removing = null;
              }),
            )
            .child(this.button("remove-ok", "Move to Trash", t, () => this.remove(m.name))),
        ),
      )
      .child(
        div()
          .flex_1()
          .min_h(t.component.row.height * EDITOR_ROWS)
          .rounded(t.radius.md)
          .border(t.component.line.width)
          .border_color(t.border)
          .overflow_hidden()
          .child(Editor.new(this.editor).font_family(MONO).text_size(t.type.footnote.size).size_full()),
      )
      .child(
        h_flex()
          .gap(t.space["4"])
          .items_center()
          .child(div().flex_1().min_w(0).child(note))
          .child(this.button("settings-revert", "Revert", t, () => this.revert()))
          .child(this.button("settings-save", "Save", t, () => this.save())),
      );
  }

  // The skill's and the command's state, asked again (the command's off
  // the UI thread: it asks your shell for its PATH).
  refreshAI(cx) {
    this.skill = skillStatus();
    if (this.askingCli) return;
    this.askingCli = true;
    cx.spawn(async (cx) => {
      const cli = await cliStatus().catch(() => null);
      this.askingCli = false;
      this.cli = cli;
      cx.notify();
    });
  }

  // A button in the skill's or the command's row.
  setupAction(which, action, cx) {
    this.aiError[which] = null;
    if (action === "confirm") {
      this.confirming = which;
      return;
    }
    if (action === "cancel") {
      this.confirming = null;
      return;
    }
    const replace = action === "replace";
    this.confirming = null;
    const why = which === "skill" ? installSkill(replace) : installCli(replace);
    this.aiError[which] = why ?? null;
    this.refreshAI(cx);
  }

  // Makes the mod named in the field, and copies its starter prompt.
  createMod(cx) {
    const name = this.modName.value().trim();
    this.newError = null;
    if (!validModName(name)) {
      this.newError = "A mod's name is lowercase letters, digits and dashes, starting with a letter (like world-clock).";
      return;
    }
    const made = newMod(name);
    if (!made || made.error) {
      this.newError = made?.error ?? "Managr couldn't make it.";
      return;
    }
    this.made = made;
    cx.write_to_clipboard(made.prompt);
    this.modName.set_value("");
    this.mods = modList();
  }

  // One step of the setup: a title, what's there now, its buttons.
  setupRow(id, title, view, error, t, run) {
    return v_flex()
      .id(id)
      .gap(t.space["3"])
      .py(t.space["6"])
      .border_b(t.component.line.width)
      .border_color(t.border)
      .child(div().text_size(t.type.body.size).font_weight(t.type.headline.weight).text_color(t.fg).child(title))
      .child(div().text_size(t.type.footnote.size).text_color(view.tone === "alert" ? t.danger : t.muted).child(view.text))
      .when(Boolean(error), (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.danger).child(error)))
      .when(view.buttons.length > 0, (el) => el.child(h_flex().gap(t.space["4"]).children(view.buttons.map((b) => this.button(b.id, b.label, t, (cx) => run(b.action, cx))))));
  }

  aiPage(t) {
    const cli = cliView(this.cli, this.confirming === "cli");
    const made = this.made;
    return v_flex()
      .id("ai-page")
      .flex_1()
      .min_w(0)
      .h_full()
      .pl(t.space["8"])
      .overflow_y_scroll()
      .child(div().text_size(t.type.title.size).font_weight(t.type.headline.weight).text_color(t.fg).child("Write mods with AI"))
      .child(
        div()
          .text_size(t.type.footnote.size)
          .text_color(t.muted)
          .pt(t.space["2"])
          .child("A coding agent such as Claude Code can write mods for you. Set it up once, then start each mod here. Nothing is installed until you click."),
      )
      .child(this.setupRow("ai-skill", "1. The Claude Code skill", skillView(this.skill, this.confirming === "skill"), this.aiError.skill, t, (action, cx) => this.setupAction("skill", action, cx)))
      .child(
        this.setupRow("ai-cli", "2. The managr command", cli, this.aiError.cli, t, (action, cx) => this.setupAction("cli", action, cx)).when(Boolean(cli.pathHelp), (el) =>
          el
            .child(div().text_size(t.type.footnote.size).text_color(t.muted).child(cli.pathHelp.text))
            .child(
              h_flex()
                .gap(t.space["4"])
                .items_center()
                .child(div().flex_1().min_w(0).p(t.space["3"]).rounded(t.radius.md).bg(t.tile).font_family(MONO).text_size(t.type.footnote.size).text_color(t.fg).child(cli.pathHelp.line))
                .child(this.button("copy-path-line", "Copy", t, (cx) => cx.write_to_clipboard(cli.pathHelp.line))),
            ),
        ),
      )
      .child(
        v_flex()
          .id("ai-new")
          .gap(t.space["3"])
          .py(t.space["6"])
          .child(div().text_size(t.type.body.size).font_weight(t.type.headline.weight).text_color(t.fg).child("3. A new mod"))
          .child(
            div()
              .text_size(t.type.footnote.size)
              .text_color(t.muted)
              .child("Managr makes its folder in your mods folder, with a starting point that passes managr check, and copies a prompt for your agent."),
          )
          .child(
            h_flex()
              .gap(t.space["4"])
              .items_center()
              .child(div().id("new-mod-name").w(t.component.menu.width).child(Input.new(this.modName)))
              .child(this.button("new-mod-create", "Create", t, (cx) => this.createMod(cx))),
          )
          .when(Boolean(this.newError), (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.danger).child(this.newError)))
          .child(
            div()
              .text_size(t.type.footnote.size)
              .text_color(t.fg)
              .child("A mod only gets the capabilities it declares in its mod.json, each with a reason. Preferences › Permissions shows each one with its reason."),
          )
          .when(Boolean(made), (el) =>
            el
              .child(
                div()
                  .id("new-mod-made")
                  .p(t.space["4"])
                  .rounded(t.radius.md)
                  .bg(t.tile)
                  .text_size(t.type.footnote.size)
                  .text_color(t.fg)
                  .child(`Made ${made.path}. A starter prompt is on the clipboard: paste it into your agent and say what the mod should do.`),
              )
              .child(
                h_flex()
                  .gap(t.space["4"])
                  .child(this.button("new-mod-finder", "Show in Finder", t, () => revealMod(made.name)))
                  .child(this.button("new-mod-terminal", "Open in Terminal", t, () => openInTerminal(made.name)))
                  .child(this.button("new-mod-copy", "Copy Prompt Again", t, (cx) => cx.write_to_clipboard(made.prompt))),
              ),
          ),
      );
  }

  // One permission: what it's for, who uses it, its status, and a button
  // to allow it in System Settings.
  permissionRow(p, t, id) {
    const look = statusLook(p.status);
    const color = look.tone === "bad" ? t.danger : look.tone === "good" ? t.fg : t.muted;
    const action = permissionAction(p);
    return h_flex()
      .id(`perm-${id}`)
      .gap(t.space["6"])
      .items_center()
      .py(t.space["4"])
      .border_b(t.component.line.width)
      .border_color(t.border)
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(t.type.body.size).text_color(t.fg).child(p.title))
          .child(div().text_size(t.type.footnote.size).text_color(t.muted).child(p.why))
          .when(Boolean(p.ifNot), (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.muted).child(p.ifNot)))
          .when(Boolean(p.mods), (el) => el.children(usedBy(p.mods).map((line) => div().text_size(t.type.footnote.size).text_color(t.dim).pt(t.space["1"]).child(line)))),
      )
      .child(
        h_flex()
          .gap(t.space["3"])
          .items_center()
          .when(Boolean(look.icon), (el) => el.child(svg(`icons/${look.icon}.svg`).size(t.component.icon.tileGlyph).text_color(color)))
          .child(div().text_size(t.type.footnote.size).font_weight(t.type.label.weight).text_color(color).child(p.label)),
      )
      .when(Boolean(action), (el) =>
        el.child(this.button(`open-${id}`, action.label, t, () => openSystemSettings(p.settingsUrl))),
      );
  }

  heading(text, t) {
    return div().text_size(t.type.body.size).font_weight(t.type.headline.weight).text_color(t.fg).pt(t.space["6"]).pb(t.space["1"]).child(text);
  }

  // Managr's permissions, each with the built-in mods using it; then the
  // helper apps of mods you added (what macOS asks about for one is that
  // mod's, under its own name).
  permissionsPage(t) {
    const { managr = [], helpers = [], unused = [] } = this.perms ?? NO_PERMISSIONS;
    const relaunch = managr.some((p) => p.needsRelaunch);
    return v_flex()
      .id("permissions")
      .size_full()
      .gap(t.space["2"])
      .overflow_y_scroll()
      .child(div().text_size(t.type.title.size).font_weight(t.type.headline.weight).text_color(t.fg).pb(t.space["2"]).child("Permissions"))
      .child(div().text_size(t.type.footnote.size).text_color(t.muted).pb(t.space["4"]).child("Built-in mods use Managr's permissions. Mods you add ask under their own names, so you can allow one and not another."))
      .when(relaunch, (el) =>
        el.child(
          h_flex()
            .gap(t.space["4"])
            .items_center()
            .p(t.space["4"])
            .mb(t.space["4"])
            .rounded(t.radius.md)
            .bg(t.tile)
            .child(div().flex_1().text_size(t.type.footnote.size).text_color(t.fg).child("Something was allowed since Managr started. Relaunch Managr to use it."))
            .child(this.button("relaunch", "Relaunch Managr", t, () => relaunchManagr())),
        ),
      )
      .child(this.heading("Managr", t))
      .children(managr.map((p) => this.permissionRow(p, t, `managr-${p.key}`)))
      .when(helpers.length > 0, (el) => el.child(this.heading("Mods you added", t)))
      .children(
        helpers.map((g) =>
          v_flex()
            .pt(t.space["4"])
            .child(div().text_size(t.type.footnote.size).font_weight(t.type.headline.weight).text_color(t.fg).child(`${g.title} (${g.app})`))
            .child(div().text_size(t.type.footnote.size).text_color(t.dim).child(g.capabilities.length ? "It says it uses:" : "It declares no capabilities."))
            .children(
              g.capabilities.map((c) => {
                const line = capabilityLine(c);
                return div().text_size(t.type.footnote.size).text_color(line.broad ? t.danger : line.sensitive ? t.fg : t.dim).child(line.text);
              }),
            )
            .when(!g.running, (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.dim).py(t.space["3"]).child("Not running now: what it's allowed shows once its mod next asks.")))
            .when(g.running && g.permissions.length === 0, (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.dim).py(t.space["3"]).child("Hasn't asked for anything yet.")))
            .children(g.permissions.map((p) => this.permissionRow(p, t, `${g.mod}-${p.title}`))),
        ),
      )
      .when(unused.length > 0, (el) =>
        el
          .child(this.heading("No longer used", t))
          .child(
            div()
              .text_size(t.type.footnote.size)
              .text_color(t.muted)
              .child(
                "No mod uses these helper apps now. In System Settings › Privacy & Security, remove their entries (Automation, Calendars, Screen Recording, Location), then delete the helper.",
              ),
          )
          .when(Boolean(this.helperError), (el) => el.child(div().text_size(t.type.footnote.size).text_color(t.danger).child(this.helperError)))
          .children(
            unused.map((app) =>
              h_flex()
                .gap(t.space["4"])
                .items_center()
                .py(t.space["2"])
                .child(div().flex_1().text_size(t.type.footnote.size).text_color(t.fg).child(app))
                .child(
                  this.button(`delete-${app}`, "Delete helper", t, (cx) => {
                    this.helperError = deleteHelper(app);
                    this.refreshPermissions(cx);
                  }),
                ),
            ),
          ),
      );
  }

  render() {
    const t = theme();
    const p = props();
    // The size it opens at, then the window's.
    const w = p.width >= 700 ? p.width : WIDTH;
    const h = p.height > 0 ? p.height : HEIGHT;
    const content = this.section === "permissions" ? this.permissionsPage(t) : h_flex().size_full().child(this.modList(t)).child(this.ai ? this.aiPage(t) : this.modDetail(t));
    return h_flex()
      .w(w)
      .h(h)
      .bg(t.surface)
      .font_family(t.font)
      .text_color(t.fg)
      .child(this.sidebar(t))
      .child(div().flex_1().min_w(0).h_full().px(t.space["12"]).pt(t.space["8"]).pb(t.space["12"]).child(content));
  }
}
