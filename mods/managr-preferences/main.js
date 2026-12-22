// Managr Preferences: Mods and Permissions, as a tile (its own app in
// ⌘-Tab). Mods lists every installed mod with its switch and, beside it,
// the selected mod's block of settings.json in a JSON editor (the settings
// it accepts described, unset ones commented out). Permissions shows
// Managr's (not this app's), by permission with the built-in mods using
// each, then the helper apps of mods you added.
// Managr always loads the built-in copy of this mod, so a broken mod of
// yours can't lock you out of the place you'd fix it.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, Editor, EditorState } from "gpui-base";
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
  copyMod,
  dropModCopy,
  revealMod,
  permissions,
  openSystemSettings,
  relaunchManagr,
  deleteHelper,
} from "managr";
import { pickSelected, statusLook, permissionAction, usedBy, capabilityLine, NO_PERMISSIONS } from "./prefs.js";

const SECTIONS = [
  { id: "mods", title: "Mods", icon: "blocks" },
  { id: "permissions", title: "Permissions", icon: "shield-check" },
];

// The window's size the first time it opens (after that, the window's).
const WIDTH = 980;
const HEIGHT = 680;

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
    this.load(this.selected);
    // Each second: the mods (a switch flipped elsewhere), and the block if
    // settings.json changed under it; Managr's permissions every two.
    let tick = 0;
    cx.timer.every(1000, (cx) => {
      tick += 1;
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

  button(id, label, t, run) {
    return div()
      .id(id)
      .flex_none()
      .h(26)
      .px(10)
      .flex()
      .items_center()
      .rounded(6)
      .border(1)
      .border_color(t.border)
      .text_size(12)
      .text_color(t.fg)
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        run(cx);
        cx.notify();
      })
      .child(label);
  }

  toggle(id, on, t, flip) {
    return div()
      .id(id)
      .flex_none()
      .w(28)
      .h(16)
      .p(2)
      .rounded(8)
      .flex()
      .when(on, (el) => el.justify_end())
      .bg(on ? t.fg : t.border)
      .on_click((_e, cx) => {
        cx.stop_propagation();
        flip();
        cx.notify();
      })
      .child(div().size(12).rounded(6).bg(on ? t.column : t.muted));
  }

  sidebar(t) {
    return v_flex()
      .w(170)
      .h_full()
      .flex_none()
      .gap(2)
      .px(8)
      .pt(12)
      .bg(t.rail)
      .border_r(1)
      .border_color(t.border)
      .children(
        SECTIONS.map((s) =>
          h_flex()
            .id(`section-${s.id}`)
            .h(32)
            .px(8)
            .gap(8)
            .items_center()
            .rounded(6)
            .text_size(13)
            .text_color(s.id === this.section ? t.fg : t.muted)
            .when(s.id === this.section, (el) => el.bg(t.tile))
            .hover((st) => st.bg(t.tile))
            .on_click((_e, cx) => {
              this.section = s.id;
              if (s.id === "permissions") this.refreshPermissions(cx);
              cx.notify();
            })
            .child(svg(`icons/${s.icon}.svg`).size(16).text_color(s.id === this.section ? t.fg : t.muted))
            .child(s.title),
        ),
      );
  }

  modList(t) {
    return v_flex()
      .id("mod-list")
      .w(210)
      .h_full()
      .flex_none()
      .gap(2)
      .pr(12)
      .border_r(1)
      .border_color(t.border)
      .overflow_y_scroll()
      .children(
        this.mods.map((m) =>
          h_flex()
            .id(`mod-${m.name}`)
            .h(36)
            .px(8)
            .gap(8)
            .items_center()
            .rounded(6)
            .when(m.name === this.selected, (el) => el.bg(t.tile))
            .hover((st) => st.bg(t.tile))
            .on_click((_e, cx) => {
              this.selected = m.name;
              this.load(m.name);
              cx.notify();
            })
            .child(svg(`icons/${m.icon}.svg`).size(16).text_color(m.enabled ? t.fg : t.dim))
            .child(div().flex_1().min_w(0).truncate().text_size(13).text_color(m.enabled ? t.fg : t.muted).child(m.title))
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
        div()
          .id("reveal-mods")
          .mt(12)
          .px(8)
          .text_size(11)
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
    const note = this.note?.saved
      ? div().text_size(11).text_color(t.fg).child("Saved. Changes apply within a second.")
      : this.note?.error
        ? div().text_size(11).text_color(t.alert).child(this.note.error)
        : div().text_size(11).text_color(t.dim).child(`"${m.name}" in ~/.config/managr/settings.json. Uncomment a setting to change it; your comments are kept.`);
    return v_flex()
      .flex_1()
      .min_w(0)
      .h_full()
      .gap(8)
      .pl(16)
      .when(Boolean(problem), (el) =>
        el.child(
          div()
            .p(8)
            .rounded(6)
            .bg(t.tile)
            .text_size(11)
            .text_color(t.alert)
            .child(`${problem}. Until it's fixed, every setting counts as unset; Managr won't write to it.`),
        ),
      )
      .child(div().text_size(17).font_weight(600).text_color(t.fg).child(m.title))
      .child(
        h_flex()
          .gap(8)
          .items_center()
          .child(div().flex_1().min_w(0).text_size(11).text_color(t.muted).child(m.notes.join(" · ")))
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
          .when(m.yours, (el) => el.child(this.button("show-mod", "Show in Finder", t, () => revealMod(m.name))))
          .when(m.builtIn && m.yours, (el) =>
            el.child(
              this.button("drop-mod", "Use Built-in", t, () => {
                const why = dropModCopy(m.name);
                this.note = why ? { error: why } : null;
                this.mods = modList();
              }),
            ),
          ),
      )
      .child(
        div()
          .flex_1()
          .min_h(220)
          .rounded(6)
          .border(1)
          .border_color(t.border)
          .overflow_hidden()
          .child(Editor.new(this.editor).font_family("Menlo").text_size(12).size_full()),
      )
      .child(
        h_flex()
          .gap(8)
          .items_center()
          .child(div().flex_1().min_w(0).child(note))
          .child(this.button("settings-revert", "Revert", t, () => this.revert()))
          .child(this.button("settings-save", "Save", t, () => this.save())),
      );
  }

  // One permission: what it's for, who uses it, its status, and a button
  // to allow it in System Settings.
  permissionRow(p, t, id) {
    const look = statusLook(p.status);
    const color = look.tone === "bad" ? t.alert : look.tone === "good" ? t.fg : t.muted;
    const action = permissionAction(p);
    return h_flex()
      .id(`perm-${id}`)
      .gap(12)
      .items_center()
      .py(8)
      .border_b(1)
      .border_color(t.border)
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(13).text_color(t.fg).child(p.title))
          .child(div().text_size(11).text_color(t.muted).child(p.why))
          .when(Boolean(p.ifNot), (el) => el.child(div().text_size(11).text_color(t.muted).child(p.ifNot)))
          .when(Boolean(p.mods), (el) => el.children(usedBy(p.mods).map((line) => div().text_size(11).text_color(t.dim).pt(2).child(line)))),
      )
      .child(
        h_flex()
          .gap(6)
          .items_center()
          .when(Boolean(look.icon), (el) => el.child(svg(`icons/${look.icon}.svg`).size(14).text_color(color)))
          .child(div().text_size(12).font_weight(500).text_color(color).child(p.label)),
      )
      .when(Boolean(action), (el) =>
        el.child(this.button(`open-${id}`, action.label, t, () => openSystemSettings(p.settingsUrl))),
      );
  }

  heading(text, t) {
    return div().text_size(13).font_weight(600).text_color(t.fg).pt(12).pb(2).child(text);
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
      .gap(4)
      .overflow_y_scroll()
      .child(div().text_size(17).font_weight(600).text_color(t.fg).pb(4).child("Permissions"))
      .child(div().text_size(11).text_color(t.muted).pb(8).child("Built-in mods use Managr's permissions. Mods you add ask under their own names, so you can allow one and not another."))
      .when(relaunch, (el) =>
        el.child(
          h_flex()
            .gap(8)
            .items_center()
            .p(8)
            .mb(8)
            .rounded(6)
            .bg(t.tile)
            .child(div().flex_1().text_size(12).text_color(t.fg).child("Something was allowed since Managr started. Relaunch Managr to use it."))
            .child(this.button("relaunch", "Relaunch Managr", t, () => relaunchManagr())),
        ),
      )
      .child(this.heading("Managr", t))
      .children(managr.map((p) => this.permissionRow(p, t, `managr-${p.key}`)))
      .when(helpers.length > 0, (el) => el.child(this.heading("Mods you added", t)))
      .children(
        helpers.map((g) =>
          v_flex()
            .pt(8)
            .child(div().text_size(12).font_weight(600).text_color(t.fg).child(`${g.title} (${g.app})`))
            .child(div().text_size(11).text_color(t.dim).child(g.capabilities.length ? "It says it uses:" : "It declares no capabilities."))
            .children(
              g.capabilities.map((c) => {
                const line = capabilityLine(c);
                return div().text_size(11).text_color(line.broad ? t.alert : line.sensitive ? t.fg : t.dim).child(line.text);
              }),
            )
            .when(!g.running, (el) => el.child(div().text_size(11).text_color(t.dim).py(6).child("Not running now: what it's allowed shows once its mod next asks.")))
            .when(g.running && g.permissions.length === 0, (el) => el.child(div().text_size(11).text_color(t.dim).py(6).child("Hasn't asked for anything yet.")))
            .children(g.permissions.map((p) => this.permissionRow(p, t, `${g.mod}-${p.title}`))),
        ),
      )
      .when(unused.length > 0, (el) =>
        el
          .child(this.heading("No longer used", t))
          .child(
            div()
              .text_size(11)
              .text_color(t.muted)
              .child(
                "No mod uses these helper apps now. In System Settings › Privacy & Security, remove their entries (Automation, Calendars, Screen Recording, Location), then delete the helper.",
              ),
          )
          .when(Boolean(this.helperError), (el) => el.child(div().text_size(11).text_color(t.alert).child(this.helperError)))
          .children(
            unused.map((app) =>
              h_flex()
                .gap(8)
                .items_center()
                .py(4)
                .child(div().flex_1().text_size(12).text_color(t.fg).child(app))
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
    const content = this.section === "permissions" ? this.permissionsPage(t) : h_flex().size_full().child(this.modList(t)).child(this.modDetail(t));
    return h_flex()
      .w(w)
      .h(h)
      .bg(t.column)
      .text_color(t.fg)
      .child(this.sidebar(t))
      .child(div().flex_1().min_w(0).h_full().px(24).pt(16).pb(24).child(content));
  }
}
