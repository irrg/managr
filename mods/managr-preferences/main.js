// Managr Preferences, as a tile (its own app in ⌘-Tab), drawn to the
// design (docs/design/2026-12-23/components.md §4 and §7): a sidebar panel
// with the close button in place of the window's red, yellow and green
// ones, and five pages, each with a title and one line under it: Rail,
// Mods (and a page per mod), Theme, Permissions, Write Mods with AI. The
// pages are in their own files; their pure logic in prefs.js and
// contrast.js.
// Managr always loads the built-in copy of this mod, so a broken mod of
// yours can't lock you out of the place you'd fix it.
import { View, div, svg } from "gpui-kit";
import { row, iconTile, iconButton, typeset, watchGuard, rearmGuard } from "managr/ui";
import { v_flex, h_flex, EditorState, InputState } from "gpui-base";
import {
  theme,
  props,
  modList,
  modDetail,
  setModSetting,
  modSettings,
  saveModSettings,
  checkSettings,
  settingsChanged,
  removeMod,
  permissions,
  windowAccess,
  themes,
  skillStatus,
  installSkill,
  cliStatus,
  installCli,
  shotsAllowed,
  setShotsAllowed,
  newMod,
  resetPermissions,
  openSetup,
  preferencesPage,
  closeWindow,
  moveWindow,
} from "managr";
import { PAGES, startPage, sidebarPage, NO_PERMISSIONS, settingControls, parseNumber, ideaName, promptWithIdea } from "./prefs.js";
import { railPage } from "./rail-page.js";
import { modsPage, modPage, modHead } from "./mods-page.js";
import { themePage } from "./theme-page.js";
import { permissionsPage } from "./permissions-page.js";
import { aiPage } from "./ai-page.js";

// The window's size the first time it opens (after that, the window's).
const WIDTH = 760;
const HEIGHT = 640;

// Whether this window is in front (none to ask, in a check or a test: in
// front).
const active = () => globalThis.window?.is_window_active?.() ?? true;

export default class Preferences extends View {
  init(_props, cx) {
    this.mods = modList() ?? [];
    this.perms = NO_PERMISSIONS;
    this.access = null;
    this.themeList = [];
    this.detail = null;
    // One mod's number and text settings, each an InputState (made here
    // or on a click, never in render), and what's wrong with each.
    this.inputs = new Map();
    this.fieldErrors = {};
    // The JSON editor for a mod's lists and objects, and which mod's block
    // it holds: the text it was loaded with (edits show as unsaved),
    // settings.json's change time then, and unsaved edits to other mods
    // kept while you look elsewhere.
    this.editor = EditorState.new({ language: "json", value: "", line_numbers: true, folding: true });
    this.editor.on("change", (_e, cx) => {
      this.force = false;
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
    this.loadedAt = settingsChanged() ?? 0;
    this.drafts = {};
    this.note = null;
    this.modNote = null;
    // The mod Remove is asking about (null: not asking); Reset… asking.
    this.removing = null;
    this.resetting = false;
    this.resetNote = null;
    this.themeNote = null;
    // Write Mods with AI: the skill's and the command's state (null until
    // asked), which of them asks whether to replace what's there, what
    // went wrong, and the mod just made.
    this.skill = null;
    this.cli = null;
    // Whether managr shot is answered (off until you turn it on).
    this.shots = false;
    this.confirming = null;
    this.aiError = {};
    this.made = null;
    this.newError = null;
    this.idea = InputState.new({ placeholder: "Show how long my last build took" });
    this.idea.on("submit", (_e, cx) => {
      this.createMod(cx);
      cx.notify();
    });
    this.closeHover = false;
    // Reset, the installs and Allow work once the window has been clear a
    // moment (MAN-41).
    watchGuard(cx);
    // Where it opens: the page its props name (a check's shots), else the
    // page Managr was asked for (setup's Write a Mod with AI…), else Rail.
    const start = startPage(props()?.page);
    this.go(start.page, cx, start.mod);
    this.openAt(preferencesPage(), cx);
    // Each second: a page asked for while open, the mods (a switch flipped
    // elsewhere), settings.json changed under a mod's page, and the page's
    // own facts (permissions every two).
    let tick = 0;
    cx.timer.every(1000, (cx) => {
      tick += 1;
      let changed = this.openAt(preferencesPage(), cx);
      const mods = modList() ?? this.mods;
      if (JSON.stringify(mods) !== JSON.stringify(this.mods)) {
        this.mods = mods;
        changed = true;
      }
      const at = settingsChanged() ?? 0;
      if (at !== this.loadedAt) {
        changed = true;
        this.loadedAt = at;
        if (this.page === "mod") this.refreshDetail(false);
        // Unsaved edits keep what they started from: Save checks it, so a
        // change made meanwhile isn't overwritten without asking.
        if (this.dirty()) {
          if (modSettings(this.editing) !== this.loaded) this.note = { error: "This block changed while you were editing. Save checks before writing; Revert shows the file's." };
        } else if (this.editing !== null) {
          this.loaded = modSettings(this.editing);
          this.editor.set_value(this.loaded);
          this.force = false;
        }
      }
      if (this.page === "theme") {
        const list = themes() ?? this.themeList;
        if (JSON.stringify(list) !== JSON.stringify(this.themeList)) {
          this.themeList = list;
          changed = true;
        }
      }
      if ((this.page === "permissions" || this.page === "mod") && tick % 2 === 0) this.refreshPermissions(cx);
      if (changed) cx.notify();
    });
  }

  // Shows a page (and for "mod", which mod), reading what it needs.
  go(page, cx, mod = null) {
    this.page = page;
    this.removing = null;
    this.resetting = false;
    if (page === "mod") this.openMod(mod);
    if (page === "permissions" || page === "mod") {
      this.access = windowAccess() ?? null;
      this.refreshPermissions(cx);
    }
    if (page === "theme") this.themeList = themes() ?? [];
    if (page === "ai") this.refreshAI(cx);
    // A new page under the pointer: its guarded buttons wait afresh.
    rearmGuard();
    cx?.notify?.();
  }

  // Shows the page Managr was asked to open Preferences at: "ai". True if
  // it moved.
  openAt(page, cx) {
    if (page !== "ai") return false;
    this.go("ai", cx);
    return true;
  }

  // One mod's page: its settings and their fields, and its block in the
  // editor (for lists and objects).
  openMod(name) {
    this.mod = name;
    this.modNote = null;
    this.fieldErrors = {};
    this.refreshDetail(true);
    this.load(name);
  }

  // The mod's schema and values again; `fields`: make its fields anew (on
  // opening it), else only put new values in fields that aren't being
  // edited.
  refreshDetail(fields) {
    const d = modDetail(this.mod) ?? null;
    this.detail = d && typeof d === "object" ? { schema: d.schema ?? {}, values: d.values ?? {}, capabilities: d.capabilities ?? [] } : { schema: {}, values: {}, capabilities: [] };
    const controls = settingControls(this.detail.schema, this.detail.values).filter((c) => c.kind === "number" || c.kind === "text");
    if (fields) {
      for (const input of this.inputs.values()) input.release?.();
      this.inputs = new Map();
      for (const c of controls) {
        const input = InputState.new({ value: c.value === null || c.value === undefined ? "" : String(c.value) });
        input.on("submit", (_e, cx) => this.commit(c.key, cx));
        input.on("blur", (_e, cx) => this.commit(c.key, cx));
        this.inputs.set(c.key, input);
      }
    } else {
      for (const c of controls) {
        const input = this.inputs.get(c.key);
        const text = c.value === null || c.value === undefined ? "" : String(c.value);
        if (input && !this.fieldErrors[c.key] && input.value() !== text) input.set_value(text);
      }
    }
  }

  // A field's text written as its setting, if it reads and changed.
  commit(key, cx) {
    const c = settingControls(this.detail?.schema, this.detail?.values).find((x) => x.key === key);
    const input = this.inputs.get(key);
    if (!c || !input || c.disabled) return;
    const text = input.value();
    const value = c.kind === "number" ? parseNumber(text, c) : text.trim() === "" ? null : text;
    if (value && typeof value === "object" && value.error) {
      this.fieldErrors[key] = value.error;
      cx?.notify?.();
      return;
    }
    if (value === (this.detail.values[key] ?? null)) {
      this.fieldErrors[key] = null;
      cx?.notify?.();
      return;
    }
    this.setModValue(key, value, cx);
  }

  // Writes one of the open mod's settings, and reads them back.
  setModValue(key, value, cx) {
    const why = setModSetting(this.mod, key, value);
    this.fieldErrors[key] = why ?? null;
    this.refreshDetail(false);
    this.loadedAt = settingsChanged() ?? this.loadedAt;
    if (!this.dirty() && this.editing !== null) {
      this.loaded = modSettings(this.editing);
      this.editor.set_value(this.loaded);
    }
    cx?.notify?.();
  }

  // Managr's and the mods' helpers' permissions (asked off the UI
  // thread), drawn again when they changed.
  refreshPermissions(cx) {
    // One at a time: a slow helper mustn't pile up checks, or let an older
    // answer land after a newer one.
    if (this.asking) return;
    this.asking = true;
    cx.spawn(async (cx) => {
      const perms = await Promise.resolve(permissions()).catch(() => this.perms);
      this.asking = false;
      const next = perms ?? NO_PERMISSIONS;
      if (JSON.stringify(next) === JSON.stringify(this.perms)) return;
      this.perms = next;
      cx.notify();
    });
  }

  // Reset…, confirmed: Managr's own privacy entries cleared, then window
  // access asked for again (setup's Windows step).
  reset(cx) {
    this.resetting = false;
    const why = resetPermissions();
    this.resetNote = why ? { text: `Managr couldn't reset everything: ${why}`, error: true } : { text: "Reset. Managr asks for window access now, and for the others when a mod next needs them. Screen Recording applies after a relaunch." };
    // One command resets everything: ask for window access again only
    // when it worked.
    if (!why) openSetup("windows");
    this.access = windowAccess() ?? this.access;
    this.refreshPermissions(cx);
    cx?.notify?.();
  }

  dirty() {
    return this.editing !== null && this.editor.value() !== this.loaded;
  }

  // Puts a mod's block in the editor, keeping unsaved edits to the one it
  // held as a draft.
  load(name) {
    if (this.editing !== null && this.dirty()) this.drafts[this.editing] = this.editor.value();
    const saved = modSettings(name) ?? "";
    const text = this.drafts[name] ?? saved;
    delete this.drafts[name];
    this.editor.set_value(text);
    this.loaded = saved;
    this.loadedAt = settingsChanged() ?? 0;
    this.editing = name;
    this.force = false;
    const problem = checkSettings(text, name);
    this.note = problem ? { error: problem } : null;
  }

  // Remove, once asked: the mod goes, and the list shows what's left.
  remove(name) {
    this.removing = null;
    const why = removeMod(name);
    this.mods = modList() ?? this.mods;
    if (!this.mods.some((x) => x.name === name)) {
      delete this.drafts[name];
      this.editing = null;
      this.go("mods");
    }
    if (why) this.modNote = why;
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
    this.loaded = modSettings(this.editing);
    this.editor.set_value(this.loaded);
    this.loadedAt = settingsChanged();
    delete this.drafts[this.editing];
    this.refreshDetail(false);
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

  // The skill's and the command's state, asked again (the command's off
  // the UI thread: it asks your shell for its PATH).
  refreshAI(cx) {
    this.skill = skillStatus() ?? null;
    this.shots = shotsAllowed() === true;
    if (this.askingCli) return;
    this.askingCli = true;
    cx?.spawn?.(async (cx) => {
      const cli = await Promise.resolve(cliStatus()).catch(() => null);
      this.askingCli = false;
      this.cli = cli ?? null;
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

  // The switch for managr shot.
  setShots(on, cx) {
    this.aiError.shots = setShotsAllowed(on) ?? null;
    this.shots = shotsAllowed() === true;
    cx?.notify?.();
  }

  // Makes a mod from what it should do: a folder name from its words (the
  // next free one if that's taken), and its starter prompt, with what you
  // said, on the clipboard.
  createMod(cx) {
    const idea = this.idea.value().trim();
    this.newError = null;
    if (!idea) {
      this.newError = "Say what it should do, in a few words.";
      return;
    }
    const base = ideaName(idea);
    let made = null;
    for (let i = 1; i <= 9; i++) {
      made = newMod(i === 1 ? base : `${base}-${i}`);
      if (made && !made.error) break;
      if (!/already/.test(made?.error ?? "")) break;
    }
    if (!made || made.error) {
      this.newError = made?.error ?? "Managr couldn't make it.";
      return;
    }
    this.made = { ...made, prompt: promptWithIdea(made.prompt, idea) };
    cx.write_to_clipboard(this.made.prompt);
    this.idea.set_value("");
    this.mods = modList() ?? this.mods;
  }

  // The close button, in the sidebar in place of the window's own (§4):
  // a circle in t.input (t.border behind), t.solid with an x under the
  // pointer.
  close(t) {
    const c = t.component;
    const circle = this.closeHover ? t.solid : active() ? t.input : t.border;
    return div()
      .id("close")
      .size(t.space["12"])
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .on_hover((inside, cx) => {
        this.closeHover = inside;
        cx?.notify?.();
      })
      .on_mouse_down("left", (_e, cx) => cx?.stop_propagation?.())
      .on_click(() => closeWindow())
      .child(
        div()
          .size(c.tile.closeSize)
          .rounded(t.radius.full)
          .bg(circle)
          .flex()
          .items_center()
          .justify_center()
          .when(this.closeHover, (el) => el.child(svg("icons/x.svg").size(t.space["5"]).text_color(t.onSolid))),
      );
  }

  // The sidebar: a panel set in from the window's edges (§4), the close
  // button on top (the strip beside it drags the window), then the pages.
  sidebar(t) {
    const c = t.component;
    const here = sidebarPage(this.page);
    return div()
      .h_full()
      .flex_none()
      .p(c.tile.sidebarInset)
      .pr(0)
      .child(
        v_flex()
          .id("sidebar")
          .w(c.tile.sidebarWidth)
          .h_full()
          .px(t.space["4"])
          .gap(t.space["1"])
          .rounded(c.tile.sidebarRadius)
          .bg(t.rail)
          .border(c.line.width)
          .border_color(t.border)
          .child(h_flex().id("sidebar-top").min_h(c.tile.barHeight).items_center().on_mouse_down("left", () => moveWindow()).child(this.close(t)))
          .children(
            PAGES.map((p) => {
              const el = row(p.title, null, {
                id: `page-${p.id}`,
                icon: iconTile(p.icon, p.color),
                current: this.page === p.id,
                onClick: (_e, cx) => this.go(p.id, cx),
              });
              // One mod's page is under Mods: marked, and Mods still leads
              // back to the list.
              return here === p.id && this.page !== p.id ? el.bg(t.selected) : el;
            }),
          ),
      );
  }

  // A page's title, the line under it, and Back on a mod's page. It drags
  // the window, as a title bar would.
  head(t, title, line, back) {
    const c = t.component;
    return v_flex()
      .id("page-head")
      .px(c.row.paddingX)
      .pt(c.tile.sidebarInset + c.tile.padding)
      .gap(t.space["1"])
      .on_mouse_down("left", () => moveWindow())
      .child(
        h_flex()
          .gap(t.space["2"])
          .items_center()
          .when(back, (el) =>
            el.child(
              div()
                .on_mouse_down("left", (_e, cx) => cx?.stop_propagation?.())
                .child(iconButton("chevron-left", { id: "back", label: "Back to Mods", onClick: (_e, cx) => this.go("mods", cx) })),
            ),
          )
          .child(typeset(div(), t.type.title).text_color(t.fg).child(title)),
      )
      .when(Boolean(line), (el) => el.child(typeset(div(), t.type.footnote).text_color(t.muted).child(line)));
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props() ?? {};
    // The size it opens at, then the window's.
    const w = p.width >= 400 ? p.width : WIDTH;
    const h = p.height > 0 ? p.height : HEIGHT;
    const info = this.page === "mod" ? modHead(this) : PAGES.find((x) => x.id === this.page) ?? PAGES[0];
    const body = { rail: railPage, mods: modsPage, mod: modPage, theme: themePage, permissions: permissionsPage, ai: aiPage }[this.page] ?? railPage;
    return h_flex()
      .w(w)
      .h(h)
      .items_start()
      .bg(t.surface)
      .font_family(t.font)
      .text_color(t.fg)
      .child(this.sidebar(t))
      .child(
        v_flex()
          .id("content")
          .flex_1()
          .min_w(0)
          .h_full()
          .overflow_y_scroll()
          .px(c.tile.padding)
          .pb(c.tile.padding)
          .gap(c.section.gap)
          .child(this.head(t, info.title, info.line, this.page === "mod"))
          .children(body(this, t)),
      );
  }
}
