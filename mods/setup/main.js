// Setup: Managr's first-run card beside the rail (docs/design/2026-12-23/
// components.md §6). Three steps, Rail, Windows and Dock, then Finished,
// with a step bar on top and Set Up Later. Managr opens it on first launch
// (no record that setup ran), from Preferences › Rail › Open Setup, and from
// the gear while window access was skipped; it's a surface that places
// itself beside the rail and follows it when the rail moves.
//
// - Rail: picking an edge moves the real rail at once (the rail's `side`).
//   On first launch the choice starts at the Dock's edge.
// - Windows: the one permission asked for here. On macOS 27.3 and later
//   it's added by hand in System Settings, so the card lists the steps
//   first; Allow asks macOS once, opens the page, and the card waits for it.
// - Dock: Keep (the default) or Hide, written on Finish only: nothing
//   hides without a click, and Set Up Later leaves the Dock alone.
//
// What it did goes into state.json (saveSetupState). Its width is the
// theme's: a scoped `card.width` for this mod in Managr's theme.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { card, section, row, button, badge, iconTile, permission, choice, typeset, watchGuard, rearmGuard } from "managr/ui";
import {
  theme,
  props,
  settings,
  setSetting,
  shared,
  screens,
  setFrame,
  closeWindow,
  checking,
  windowAccess,
  askWindowAccess,
  setupState,
  saveSetupState,
  dockEdge,
  openPreferences,
} from "managr";
import {
  STEPS,
  STEP_NAMES,
  EDGES,
  EDGE_NAMES,
  startStep,
  isRerun,
  isFirstLaunch,
  edgeOf,
  accessOf,
  windowsCard,
  accessSteps,
  accessNote,
  allowedNote,
  laterRecord,
  dockOf,
  dockWrite,
  cardFrame,
} from "./setup.js";

// How often it follows the rail, and checks window access (every fourth).
const TICK = 250;
const ACCESS_EVERY = 4;

export default class Setup extends View {
  init(_props, cx) {
    const p = props();
    // In a check, a preview: the state comes from props (`access`,
    // `byHand` and `page`, `waiting`, `skipped`, `rerun`).
    const preview = checking();
    const record = setupState();
    this.rerun = preview ? p.rerun === true : isRerun(record);
    this.skipped = preview ? p.skipped === true : record?.windows === "skipped";
    this.access = accessOf(preview ? { ...windowAccess(), ...previewAccess(p) } : windowAccess());
    this.waiting = preview && p.waiting === true;
    this.step = startStep(p.step);
    // Opened at Windows while it was skipped (the gear): that card first.
    this.fromGear = this.step === "windows" && this.skipped && this.access.status !== "allowed";
    // Done: every step on a rerun; else those before the one it opens at.
    this.finished = new Set(this.rerun ? STEPS : STEPS.slice(0, Math.max(0, STEPS.indexOf(this.step === "finished" ? "dock" : this.step))));
    const rail = settings("rail");
    this.dock = dockOf(rail.hide_dock);
    // First launch: the rail starts at the Dock's edge, the default choice.
    if (!preview && isFirstLaunch(record)) {
      const edge = dockEdge();
      if (EDGES.includes(edge) && edge !== rail.side) setSetting("side", edge, "rail");
    }
    this.size = null;
    this.placed = null;
    this.ticks = 0;
    this.place();
    cx.timer.every(TICK, (cx) => this.tick(cx));
    // Its Allow and Finish work once the card has been clear a moment (MAN-41).
    watchGuard(cx);
  }

  tick(cx) {
    this.place();
    this.ticks += 1;
    if (checking() || this.ticks % ACCESS_EVERY !== 0) return;
    const before = JSON.stringify(this.access);
    this.access = accessOf(windowAccess());
    if (this.access.status === "allowed" && this.waiting) {
      this.waiting = false;
      // Allowed now: the gear's dot goes.
      if (this.skipped) this.save({ windows: null });
      this.skipped = false;
    }
    if (JSON.stringify(this.access) !== before) cx.notify();
  }

  // Beside the rail (as it shares its frame), at the size it draws.
  place() {
    const t = theme();
    const size = this.size ?? { width: t.component.card.width, height: t.component.card.width };
    const main = screens().find((s) => s.main);
    const frame = cardFrame(shared("rail.frame"), size, t.space["5"], main?.visible);
    if (!frame) return;
    const key = JSON.stringify(frame);
    if (key === this.placed) return;
    this.placed = key;
    setFrame(frame);
  }

  save(patch) {
    if (checking()) return;
    try {
      saveSetupState(patch);
    } catch {
      // Managr's log says why (state.json that doesn't read); the card
      // carries on, and opens again next launch.
    }
  }

  go(step, cx) {
    this.step = step;
    this.fromGear = false;
    // A new step under the pointer: its guarded buttons wait afresh.
    rearmGuard();
    cx.notify();
  }

  // Set Up Later: closes, keeping what's chosen (the rail's edge), the
  // Dock as it is.
  later() {
    this.save(laterRecord(this.access.status));
    closeWindow();
  }

  // Done: set up for good.
  close() {
    this.save({ done: true, later: false });
    closeWindow();
  }

  // Finish: the Dock as chosen (only now), then Finished.
  finish(cx) {
    const write = dockWrite(this.dock, settings("rail").hide_dock);
    if (write !== undefined) setSetting("hide_dock", write, "rail");
    this.finished.add("dock");
    this.save({ done: true, later: false });
  }

  // Allow (and Open Again): macOS asks once, System Settings opens, and
  // the card waits for the answer.
  allow(cx) {
    askWindowAccess();
    this.waiting = true;
    cx.notify();
  }

  // Not Now: skipped, on to the Dock.
  notNow(cx) {
    this.skipped = true;
    this.save({ windows: "skipped" });
    this.go("dock", cx);
  }

  // The step bar: done ones with a check (clickable, as any is on a
  // rerun), the current one in fg and bold; Set Up Later at the end.
  stepBar(t) {
    const c = t.component;
    const at = STEPS.indexOf(this.step);
    const steps = STEPS.map((s, i) => {
      const current = s === this.step;
      const done = this.finished.has(s);
      const open = !current && (done || i < at);
      return typeset(h_flex(), t.type.footnote)
        .id(`step-${s}`)
        .items_center()
        .gap(t.space["2"])
        .px(t.space["2"])
        .rounded(t.radius.sm)
        .text_color(current ? t.fg : t.dim)
        .when(current, (el) => el.font_weight(t.type.headline.weight))
        .when(open, (el) => el.hover((st) => st.bg(t.hover)).on_click((_e, cx) => this.go(s, cx)))
        .when(done, (el) => el.child(svg("icons/check.svg").size(c.icon.smallSize).text_color(current ? t.fg : t.dim)))
        .child(STEP_NAMES[s]);
    });
    const laterLink = typeset(div(), t.type.footnote)
      .id("set-up-later")
      .px(t.space["2"])
      .rounded(t.radius.sm)
      .text_color(t.dim)
      .hover((st) => st.bg(t.hover).text_color(t.fg))
      .on_click(() => this.later())
      .child("Set Up Later");
    return h_flex().px(c.row.paddingX).items_center().gap(t.space["2"]).children(steps).child(div().flex_1()).child(laterLink);
  }

  // A step's title and its sentence, lined up with the rows.
  heading(t, title, body) {
    return v_flex()
      .px(t.component.row.paddingX)
      .gap(t.space["1"])
      .child(typeset(div(), t.type.title).text_color(t.fg).child(title))
      .when(Boolean(body), (el) => el.child(typeset(div(), t.type.body).text_color(t.muted).child(body ?? "")));
  }

  // Back, then what comes next (the last one primary).
  footer(t, back, ...actions) {
    return h_flex()
      .items_center()
      .gap(t.component.button.gap)
      .when(Boolean(back), (el) => el.child(button("Back", { id: "back", large: true, onClick: (_e, cx) => this.go(back, cx) })))
      .child(div().flex_1())
      .children(actions.filter(Boolean));
  }

  // The choices in a raised box, side by side.
  choices(t, ...tiles) {
    return h_flex().items_start().gap(t.space["2"]).p(t.space["2"]).rounded(t.component.section.radius).bg(t.raised).children(tiles);
  }

  // A rail's mark in a picture: a bar along `edge`, `inset` in.
  railMark(t, edge, color, inset) {
    const bar = div().absolute().rounded(t.radius.full).bg(color);
    if (edge === "bottom") return div().absolute().bottom(inset).left(0).right(0).flex().justify_center().child(div().w(t.space["12"]).h(t.space["2"]).rounded(t.radius.full).bg(color));
    return (edge === "left" ? bar.left(inset) : bar.right(inset)).top(t.space["2"]).bottom(t.space["2"]).w(t.space["2"]);
  }

  railStep(t) {
    const edge = edgeOf(settings("rail").side);
    const tiles = EDGES.map((e) =>
      choice((mark) => this.railMark(t, e, mark, t.space["2"]), {
        id: `edge-${e}`,
        label: EDGE_NAMES[e],
        chosen: e === edge,
        onClick: (_e, cx) => {
          if (e !== edgeOf(settings("rail").side)) setSetting("side", e, "rail");
          cx.notify();
        },
      }),
    );
    const next = (_e, cx) => {
      this.finished.add("rail");
      this.go("windows", cx);
    };
    return [
      this.heading(t, "This is your rail", this.rerun ? "Where should it go?" : "It starts with the apps from your Dock. Where should it go?"),
      this.choices(t, ...tiles),
      this.rerun
        ? this.footer(t, null, button("Next: Windows", { id: "next", large: true, onClick: next }), button("Done", { id: "done", kind: "primary", large: true, onClick: () => this.close() }))
        : this.footer(t, null, button("Next: Windows", { id: "next", kind: "primary", large: true, onClick: next })),
    ];
  }

  // A step's number, in a circle, as the row's icon.
  number(t, n) {
    return typeset(h_flex(), t.type.caption)
      .flex_none()
      .items_center()
      .justify_center()
      .size(t.component.icon.tileSize)
      .rounded(t.radius.full)
      .bg(t.control)
      .text_color(t.fg)
      .child(String(n));
  }

  windowsStep(t) {
    const a = this.access;
    const view = windowsCard(a.status, { waiting: this.waiting, skipped: this.fromGear });
    if (view.kind === "skipped") {
      return [
        this.heading(t, "Windows and badges are off", "Your apps still open from the rail. Managr needs window access for the rest."),
        this.footer(
          t,
          null,
          button("Not Now", { id: "not-now", large: true, onClick: () => closeWindow() }),
          button("Allow…", { id: "allow-again", large: true, guarded: true, onClick: (_e, cx) => this.go("windows", cx) }),
        ),
      ];
    }
    if (view.kind === "allowed") {
      const next = (_e, cx) => {
        this.finished.add("windows");
        this.go("dock", cx);
      };
      const note = allowedNote(a);
      return [
        this.heading(t, "Managr can see your windows", null),
        section(
          note ? { note } : {},
          permission("Window access", { id: "window-access", icon: "app-window", color: "blue", why: "The rail's windows and badges", state: "allowed" }),
        ),
        this.rerun
          ? this.footer(t, "rail", button("Next: Dock", { id: "next", large: true, onClick: next }), button("Done", { id: "done", kind: "primary", large: true, onClick: () => this.close() }))
          : this.footer(t, "rail", button("Next: Dock", { id: "next", kind: "primary", large: true, onClick: next })),
      ];
    }
    const partial = view.kind === "partial";
    const steps = accessSteps(a, view.kind).map((s, i) => row(s.title, null, { subtitle: s.subtitle, icon: this.number(t, i + 1) }));
    const actions = view.waiting
      ? [
          typeset(h_flex(), t.type.footnote)
            .id("waiting")
            .items_center()
            .gap(t.space["2"])
            .text_color(t.dim)
            .child(svg("icons/loader.svg").size(t.component.icon.smallSize).text_color(t.dim))
            .child("Waiting for macOS"),
          button("Open Again", { id: "open-again", large: true, guarded: true, onClick: (_e, cx) => this.allow(cx) }),
        ]
      : [
          button("Not Now", { id: "not-now", large: true, onClick: (_e, cx) => this.notNow(cx) }),
          button("Open System Settings", { id: "open-settings", kind: "primary", large: true, guarded: true, onClick: (_e, cx) => this.allow(cx) }),
        ];
    return [
      partial
        ? this.heading(t, "Managr can only see some apps", "That's what Choose Apps does, so the rail will miss the rest.")
        : this.heading(t, "Let Managr see your windows", "The rail needs this to list your windows, bring one forward and show badges."),
      section({ heading: "In System Settings", note: accessNote(a, view.kind) }, ...steps),
      this.footer(t, "rail", ...actions),
    ];
  }

  // A picture of the Dock choice: the rail's mark (in `mark`), and the
  // Dock's along its edge when it stays.
  dockPicture(t, keep, mark) {
    const rail = edgeOf(settings("rail").side);
    const dock = this.dockAt ?? "bottom";
    const pic = div().size_full();
    const inset = keep && rail === dock ? t.space["6"] : t.space["2"];
    const withRail = pic.child(this.railMark(t, rail, mark, inset));
    if (!keep) return withRail;
    const bar = div().absolute().rounded(t.radius.full).bg(t.dim);
    const dockBar =
      dock === "bottom"
        ? div().absolute().bottom(t.space["2"]).left(0).right(0).flex().justify_center().child(div().w(2 * t.space["12"]).h(t.space["2"]).rounded(t.radius.full).bg(t.dim))
        : (dock === "left" ? bar.left(t.space["2"]) : bar.right(t.space["2"])).top(t.space["5"]).bottom(t.space["5"]).w(t.space["2"]);
    return withRail.child(dockBar);
  }

  dockStep(t) {
    if (this.dockAt === undefined) this.dockAt = checking() ? "bottom" : dockEdge();
    const pick = (which) => (_e, cx) => {
      this.dock = which;
      cx.notify();
    };
    const tiles = [
      choice((mark) => this.dockPicture(t, true, mark), { id: "dock-keep", label: "Keep the Dock", subtitle: "Nothing changes. You have both.", chosen: this.dock === "keep", onClick: pick("keep") }),
      choice((mark) => this.dockPicture(t, false, mark), { id: "dock-hide", label: "Hide the Dock", subtitle: "More room. It comes back when you quit Managr.", chosen: this.dock === "hide", onClick: pick("hide") }),
    ];
    const finish = (_e, cx) => {
      this.finish(cx);
      if (this.rerun) return closeWindow();
      this.go("finished", cx);
    };
    return [
      this.heading(t, "Keep the Dock?", "You can change your mind in Preferences."),
      this.choices(t, ...tiles),
      this.footer(t, "windows", button(this.rerun ? "Done" : "Finish", { id: "finish", kind: "primary", large: true, guarded: true, onClick: finish })),
    ];
  }

  finishedStep(t) {
    return [
      v_flex().px(t.component.row.paddingX).child(typeset(div(), t.type.title).text_color(t.fg).child("You're set")),
      section(
        row("Red means it wants you", null, { subtitle: "Everything else can wait", icon: iconTile("message-circle", "green"), action: badge(3) }),
        row("Make the rail yours", null, { subtitle: "Drag to reorder, right-click to add a section", icon: iconTile("sparkles", "purple") }),
        row("Change anything in Preferences", null, { subtitle: "The gear in the rail. This setup is there too.", icon: iconTile("settings", "gray") }),
      ),
      h_flex()
        .items_center()
        .gap(t.component.button.gap)
        .child(button("Write a Mod with AI…", { id: "write-mod", large: true, onClick: () => openPreferences("ai") }))
        .child(div().flex_1())
        .child(button("Done", { id: "done", kind: "primary", large: true, onClick: () => this.close() })),
    ];
  }

  render() {
    const t = theme();
    const body =
      this.step === "finished" ? this.finishedStep(t) : this.step === "windows" ? this.windowsStep(t) : this.step === "dock" ? this.dockStep(t) : this.railStep(t);
    // The skipped card and Finished have no step bar.
    const bar = this.step !== "finished" && !(this.step === "windows" && this.fromGear && this.access.status !== "allowed");
    return div()
      .id("setup")
      .flex_none()
      .on_size_change((size, _cx) => {
        this.size = { width: size.width, height: size.height };
        this.place();
      })
      .child(card(bar ? this.stepBar(t) : null, ...body));
  }
}

// What a check's props say window access is (setup's previews).
function previewAccess(p) {
  const out = {};
  if (typeof p.access === "string") out.status = p.access;
  if (typeof p.byHand === "boolean") out.byHand = p.byHand;
  if (typeof p.page === "string") out.page = p.page;
  return out;
}
