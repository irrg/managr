// Sidestep inbox: every live signal in one panel, each with the action that resolves it.
// Reads signals through bin/sidestep-signal (docs/signal-format.md) and long-polls
// `sidestep-signal wait` so changes show up as they happen.

import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { checking, exec, home, nextCommand, run, theme } from "herdr";

const WAIT_SECONDS = 300;
const SNOOZE_MS = 60 * 60 * 1000;

const cli = () => `${home()}/src/sidestep/bin/sidestep-signal`;
const sidestep = (args, timeout) => exec("node", [cli(), ...args], timeout ? { timeout } : undefined);

function age(iso) {
  const s = Math.max(0, (Date.now() - Date.parse(iso)) / 1000);
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

const hidden = (sig) =>
  sig.state?.dismissed || (sig.state?.snoozedUntil && Date.parse(sig.state.snoozedUntil) > Date.now());

const URGENCY_RANK = { high: 0, normal: 1, low: 2 };

export default class Inbox extends View {
  init(_props, cx) {
    this.signals = [];
    this.error = null;
    this.loaded = false;
    this.refresh(cx);
    // Ages and snooze expiry move with the clock, not with signal changes.
    cx.timer.every(60_000, (cx) => cx.notify());
    if (checking()) return;
    cx.spawn(async (cx) => {
      for (;;) {
        const r = await sidestep(["wait", String(WAIT_SECONDS)], (WAIT_SECONDS + 10) * 1000).catch(() => null);
        if (!r || r.code !== 0) await cx.sleep(5000); // core down or node missing: don't spin
        this.refresh(cx);
      }
    });
    cx.spawn(async (cx) => {
      for (;;) {
        const c = await nextCommand();
        if (c === "refresh") this.refresh(cx);
      }
    });
  }

  refresh(cx) {
    cx.spawn(async (cx) => {
      try {
        const r = await sidestep(["ls"]);
        if (r.code !== 0) throw new Error(r.stderr.trim() || `sidestep-signal exited ${r.code}`);
        this.signals = JSON.parse(r.stdout);
        this.error = null;
      } catch (e) {
        this.error = String(e.message ?? e);
      }
      this.loaded = true;
      cx.notify();
    });
  }

  act(action) {
    if (!action) return;
    switch (action.type) {
      case "focus-pane":
        run("pane.focus", { terminal: action.terminal });
        break;
      case "open-url":
        exec("open", [action.url]);
        break;
      case "run":
        exec(action.argv[0], action.argv.slice(1));
        break;
    }
  }

  setState(sig, args, cx) {
    cx.spawn(async (cx) => {
      await sidestep(["state", sig.source, sig.id, ...args]);
      this.refresh(cx);
    });
  }

  row(sig, t) {
    const dot = sig.urgency === "high" ? t.blocked : sig.urgency === "low" ? t.dim : t.done;
    const button = (id, label, onClick) =>
      div().id(id).px(6).py(2).rounded(4).text_size(11).text_color(t.muted)
        .hover((s) => s.bg(t.hover).text_color(t.foreground))
        .on_click((_e, cx) => onClick(cx))
        .child(label);
    return v_flex().id(`sig-${sig.name}`).px(10).py(8).gap(2).rounded(6)
      .hover((s) => s.bg(t.raised))
      .on_click(() => this.act(sig.actions?.[0]))
      .child(
        h_flex().gap(8).items_center()
          .child(div().w(8).h(8).rounded(4).bg(dot))
          .child(div().flex_1().truncate().text_color(t.foreground).font_semibold().child(sig.title))
          .child(div().text_size(11).text_color(t.dim).child(age(sig.updated))))
      .when(Boolean(sig.detail), (el) =>
        el.child(div().pl(16).truncate().text_size(12).text_color(t.muted).child(sig.detail)))
      .child(
        h_flex().pl(12).gap(2)
          .children((sig.actions ?? []).map((a, i) =>
            button(`act-${sig.name}-${i}`, a.label ?? a.type, () => this.act(a))))
          .child(button(`snooze-${sig.name}`, "Snooze 1h", (cx) =>
            this.setState(sig, ["--snooze", new Date(Date.now() + SNOOZE_MS).toISOString()], cx)))
          .child(button(`dismiss-${sig.name}`, "Dismiss", (cx) => this.setState(sig, ["--dismiss"], cx))));
  }

  render(cx) {
    const t = theme();
    const shown = this.signals
      .filter((s) => !hidden(s))
      .sort((a, b) => (URGENCY_RANK[a.urgency ?? "normal"] - URGENCY_RANK[b.urgency ?? "normal"])
        || b.updated.localeCompare(a.updated));
    const quiet = this.signals.length - shown.length;
    return v_flex().size_full().bg(t.chrome).text_size(13)
      .child(
        h_flex().px(12).py(10).justify_between().items_center().border_b(1).border_color(t.border)
          .child(div().font_semibold().text_color(t.foreground).child("Signals"))
          .child(div().text_size(11).text_color(t.dim).child(
            quiet ? `${shown.length} · ${quiet} snoozed` : String(shown.length))))
      .when(Boolean(this.error), (el) =>
        el.child(div().px(12).py(8).text_size(12).text_color(t.blocked).child(this.error)))
      .child(
        v_flex().id("signals").flex_1().p(4).gap(2).overflow_y_scrollbar()
          .when(this.loaded && !this.error && shown.length === 0, (el) =>
            el.child(div().p(12).text_color(t.dim).child("Nothing needs you.")))
          .children(shown.map((s) => this.row(s, t))));
  }
}
