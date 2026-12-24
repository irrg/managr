// Preferences: the gear at the rail's end. Its card is a small menu, the
// same as Managr's menu bar item: Preferences…, the mods that open as
// tiles, Quit Managr. A click opens the card at once (the rail does that:
// the gear doesn't take the click itself).
//
// Signals that belong to no app (sent to Managr's bus without an `app`)
// show here too: a red dot on the gear, drawn like the Trash's dot, and the
// signals at the top of the card. Nothing on the rail moves for them.
//
// While window access was skipped in setup, the gear has a quiet dot
// (never an alert: nothing wants you), and its card leads back to setup's
// Windows step.
import { View, div, svg } from "gpui-kit";
import { card, section, row, badge, iconButton } from "managr/ui";
import { theme, props, openPreferences, tiles, openTile, quit, signals, openSignal, dismissSignal, closeWindow, share, setupState, windowAccess, openSetup } from "managr";
import { orphans, fingerprint } from "./orphans.js";
import { accessSkipped } from "./access.js";

export default class Preferences extends View {
  init(_props, cx) {
    this.orphans = orphans(signals());
    this.seen = fingerprint(this.orphans);
    this.skipped = accessSkipped(setupState(), windowAccess());
    // The bus is in-process, so checking each second costs next to nothing.
    cx.timer.every(1000, (cx) => {
      const skipped = accessSkipped(setupState(), windowAccess());
      if (skipped !== this.skipped) {
        this.skipped = skipped;
        cx.notify();
      }
      const list = orphans(signals());
      const now = fingerprint(list);
      if (now !== this.seen) {
        this.orphans = list;
        this.seen = now;
        cx.notify();
      }
    });
  }

  row(id, label, action) {
    return row(label, null, {
      id,
      // Done with the card: it closes (and its item stops being lit).
      onClick: () => {
        action();
        share("lit", null);
        closeWindow();
      },
    });
  }

  // One signal: its title and detail, after a badge (alert when it's
  // urgent); a click runs its first action, × hides it until it's sent
  // again.
  signalRow(s) {
    const key = `${s.source}-${s.id}`;
    return row(s.title, null, {
      id: `signal-${key}`,
      subtitle: s.detail || null,
      icon: badge(true, { kind: s.urgency === "high" ? "alert" : "quiet" }),
      onClick: () => openSignal(s.source, s.id),
      action: iconButton("x", {
        id: `dismiss-${key}`,
        label: "Dismiss",
        onClick: (_e, cx) => {
          cx.stop_propagation();
          dismissSignal(s.source, s.id);
          this.orphans = this.orphans.filter((o) => o !== s);
          this.seen = fingerprint(this.orphans);
          cx.notify();
        },
      }),
    });
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    if (p.place === "rail") {
      // Sized from the rail's icon size (a setting; 40 is standard).
      const k = p.height / 40;
      const glyph = Math.round(c.icon.size * k);
      // Something wants you that belongs to no app: an alert dot on the
      // gear's upper corner, where the Trash has its quiet one.
      const edge = (side) => (side - glyph) / 2 - c.badge.dot / 2;
      return div()
        .id("preferences")
        .w(p.width)
        .h(p.height)
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .child(svg("icons/settings.svg").size(glyph).text_color(t.muted))
        .when(this.orphans.length > 0, (el) => el.child(div().absolute().top(edge(p.height)).right(edge(p.width)).child(badge(true))))
        // Window access skipped: a quiet dot, where the alert one goes
        // (which replaces it).
        .when(this.skipped && this.orphans.length === 0, (el) => el.child(div().absolute().top(edge(p.height)).right(edge(p.width)).child(badge(true, { kind: "quiet" }))));
    }
    const list = tiles();
    // Managr's menu: what wants you, then Preferences and the tiles, then
    // Quit, each group its own.
    return card(
      { title: "Managr", bare: true },
      this.orphans.length > 0 ? section(...this.orphans.map((s) => this.signalRow(s))) : null,
      // Back to setup's Windows step.
      this.skipped
        ? section(
            row("Windows and badges are off", null, {
              id: "setup-windows",
              subtitle: "Allow window access…",
              icon: badge(true, { kind: "quiet" }),
              onClick: () => {
                openSetup("windows");
                share("lit", null);
                closeWindow();
              },
            }),
          )
        : null,
      section(this.row("open-preferences", "Preferences…", () => openPreferences()), ...list.map((m) => this.row(`tile-${m.name}`, `Open ${m.title}`, () => openTile(m.name)))),
      section(this.row("quit", "Quit Managr", () => quit())),
    );
  }
}
