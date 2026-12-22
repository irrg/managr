// Popover: an app's popover as a container mod, opened by apps on
// hover. It shows the mod the popover routes give the app (music,
// calendar, the window preview…) or, with none, the app's tabs (a browser)
// or windows to pick from. Its window fits what it draws (openSurface's
// `fit`), and it closes itself when the pointer leaves both it and the icon.
import { View, div, svg } from "gpui-kit";
import { v_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { theme, surface, frontWindow, screens, props, pointer, closeWindow as closeOwn, windows, raiseWindow, route, settings, request, tabs, focusTab, signals, openSignal, dismissSignal, activateApp, modTitle, shared, share, agents, asksWaiting, focusPane } from "managr";
import { appWindows, fromReader, focusPlan, spacesFrom, elsewhereOf, SPACE_KEY, contentFor, keepsOpen, capped, popRect, hintFor, agentHint, agentLook, isCurrent } from "./pop.js";

// Brings a window forward (see focusPlan).
function focus(w) {
  const plan = focusPlan(w);
  if (plan?.spaces != null) request("spaces", "focus", { window: plan.spaces });
  else if (plan) raiseWindow(plan.raise);
}

// The spaces provider's spaces; none without one.
const spaceList = () => spacesFrom(shared(SPACE_KEY));

// How long the pointer may be away before it closes.
const GRACE = 250;

// Managr's own window reader's windows.
const windowList = () => windows() ?? [];

// Closes this window, and the row it lit stops being lit.
function closeWindow() {
  const mine = props().item ?? props().bundle;
  if (shared("lit") === mine) share("lit", null);
  closeOwn();
}

export default class Popover extends View {
  init(_props, cx) {
    const p = props();
    // A rail item (Trash, Preferences): its own card, drawn by its mod.
    // Else an app's.
    const windows = p.item ? [] : appWindows(p.bundle, spaceList(), windowList());
    // Herdr, with agents or terminals: them, and its Asks panel.
    this.herdr = !p.item && p.name?.toLowerCase() === "herdr" && agents().length > 0;
    this.content = p.item
      ? { mod: p.item, item: true }
      : this.herdr
        ? { list: [] }
        : contentFor(route(p.bundle, "popover"), windows, settings("window").preview, Date.now());
    this.away = 0;
    // What wants you in this app, first in the card; re-read each second.
    this.signals = JSON.stringify(p.item ? [] : signals().filter((x) => x.app === p.bundle));
    this.agents = JSON.stringify(this.herdr ? agents() : []);
    cx.timer.every(1000, (cx) => {
      if (this.herdr) {
        const list = JSON.stringify(agents());
        if (list !== this.agents) {
          this.agents = list;
          cx.notify();
        }
      }
      const now = JSON.stringify(props().item ? [] : signals().filter((x) => x.app === props().bundle));
      if (now !== this.signals) {
        this.signals = now;
        cx.notify();
      }
    });
    // A browser lists its tabs instead of its windows (null: not a browser).
    this.tabs = null;
    if (this.content.list && !this.herdr) {
      cx.spawn(async (cx) => {
        try {
          this.tabs = await tabs(p.bundle);
        } catch {
          this.tabs = null;
        }
        cx.notify();
      });
    }
    cx.timer.every(50, () => {
      const q = props();
      const here = popRect(q.at, { width: q.width, height: q.height }, q.fit, screens().find((x) => x.main)?.visible);
      if (keepsOpen(pointer(), q.anchor, here)) this.away = 0;
      else if ((this.away += 50) >= GRACE) closeWindow();
    });
  }

  // A window: its glyph, its title, its space when it's another; the
  // front one lit.
  windowRow(w, t, front) {
    const current = isCurrent(w, front);
    return div()
      .id(`w-${w.window_server_id ?? w.title}`)
      .h(28)
      .px(8)
      .flex()
      .items_center()
      .rounded(6)
      .text_size(13)
      .text_color(t.fg)
      .when(current, (el) => el.bg(t.tile))
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        focus(w);
        closeWindow();
      })
      .gap(8)
      .child(svg("icons/app-window.svg").size(16).flex_none().text_color(current ? t.fg : t.muted))
      .child(div().flex_1().min_w(0).truncate().child(w.title || "Untitled"))
      .when(w.elsewhere != null, (el) => el.child(div().flex_none().text_size(11).text_color(t.muted).child(w.elsewhere ?? "")));
  }

  // An agent (its state, what it's doing, where) or a plain terminal;
  // click shows it in Herdr.
  agentRow(a, t) {
    const look = agentLook(a);
    const sub = a.is_agent ? [a.detail, a.folder].filter(Boolean).join(" · ") : [a.place, a.folder].filter(Boolean).join(" · ");
    return div()
      .id(`a-${a.terminal}`)
      .px(8)
      .py(5)
      .flex()
      .items_center()
      .gap(8)
      .rounded(6)
      .hover((st) => st.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        focusPane(a.terminal);
        closeWindow();
      })
      .child(svg(`icons/${look.icon}.svg`).size(14).flex_none().text_color(look.tone === "high" ? t.alert : look.tone === "dim" ? t.dim : t.fg))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().truncate().text_size(13).text_color(t.fg).child(a.name))
          .when(Boolean(sub), (el) => el.child(div().truncate().text_size(12).text_color(t.muted).child(sub))),
      );
  }

  // Clicking the title does what clicking the icon does: the app's window
  // here, else the app.
  openApp() {
    const all = spaceList();
    const active = all.find((s) => s.active);
    const mine = all.length ? null : windowList().filter((w) => w.bundle === props().bundle);
    const here = all.length ? active?.windows.find((w) => w.bundle === props().bundle) : mine.find((w) => w.focused) ?? mine.find((w) => !w.minimized) ?? mine[0];
    if (here) focus(fromReader(here, all.length ? active.index : null));
    else activateApp(props().bundle);
    closeWindow();
  }

  // A signal: what it is and its detail. Click runs it (its first action);
  // the × hides it until it's sent again.
  signalRow(sig, t) {
    return div()
      .id(`s-${sig.source}-${sig.id}`)
      .px(8)
      .py(6)
      .flex()
      .items_center()
      .gap(8)
      .rounded(6)
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        openSignal(sig.source, sig.id);
        closeWindow();
      })
      .child(div().size(8).flex_none().rounded(4).bg(sig.urgency === "high" ? t.alert : t.muted))
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().truncate().text_size(13).text_color(t.fg).child(sig.title))
          .when(Boolean(sig.detail), (el) => el.child(div().truncate().text_size(12).text_color(t.muted).child(sig.detail))),
      )
      .child(
        div()
          .id(`x-${sig.source}-${sig.id}`)
          .size(18)
          .flex_none()
          .flex()
          .items_center()
          .justify_center()
          .rounded(9)
          .text_size(12)
          .text_color(t.dim)
          .hover((s) => s.bg(t.border).text_color(t.fg))
          .on_click((_e, cx) => {
            cx.stop_propagation();
            dismissSignal(sig.source, sig.id);
          })
          .child("×"),
      );
  }

  tabRow(tab, t) {
    return div()
      .id(`t-${tab.window}-${tab.index}`)
      .h(28)
      .px(8)
      .flex()
      .items_center()
      .rounded(6)
      .text_size(13)
      .text_color(tab.active ? t.fg : t.muted)
      .when(tab.active, (el) => el.font_weight(600))
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        focusTab(props().bundle, tab);
        closeWindow();
      })
      .child(div().truncate().child(tab.title || tab.url || "Untitled"));
  }

  // Herdr's card: its Asks panel when something's waiting, then its
  // agents, a line, and the plain terminals.
  herdrBody(t) {
    const list = JSON.parse(this.agents);
    const agentsFirst = [...list.filter((a) => a.is_agent), ...list.filter((a) => !a.is_agent)];
    const split = agentsFirst.findIndex((a) => !a.is_agent);
    const rows = [];
    agentsFirst.forEach((a, i) => {
      if (i === split && i > 0) rows.push(div().id("agents-line").h(1).mx(8).my(4).bg(t.border));
      rows.push(this.agentRow(a, t));
    });
    return v_flex()
      .when(asksWaiting(), (el) => el.child(div().pb(4).child(Mod("herdr:asks", "asks", JSON.stringify({ place: "popover", size: "card", width: 276, height: 0 })))))
      .children(rows);
  }

  // A mod in the card, in its own box when its surface asks for one
  // (radius, edge, shadow; solid, no glass).
  framed(name, el, t) {
    const look = surface(name);
    if (!look) return el;
    return div()
      .mx(8)
      .my(4)
      .overflow_hidden()
      .rounded(look.radius)
      .bg(t.column)
      .when(look.edge, (b) => b.border_1().border_color(t.border))
      .when(look.shadow, (b) => b.shadow_sm())
      .child(el);
  }

  // The app's front window, from the window server (by its pid).
  front(list) {
    const pid = list.map((w) => w.id?.pid ?? w.pid).find((p) => p != null);
    return pid == null ? null : frontWindow(pid);
  }

  // Windows as rows: with spaces, those on other spaces say which.
  listed(list) {
    const all = spaceList();
    const names = all.length ? settings("windows").spaces ?? [] : [];
    return list.map((w) => ({ ...w, elsewhere: elsewhereOf(w, all, names) }));
  }

  // Rows, at most MAX_ROWS, then how many more.
  rows(list, row, t) {
    const { shown, more } = capped(list);
    return v_flex()
      .children(shown.map((x) => row(x, t)))
      .when(more > 0, (el) => el.child(div().px(8).pt(4).text_size(12).text_color(t.muted).child(`${more} more`)));
  }

  render() {
    const t = theme();
    const p = props();
    const c = this.content;
    const sigs = JSON.parse(this.signals);
    // Nothing to show (no windows, nothing wanting you): only the app's
    // name, as a tooltip beside the icon (toward it, in this clear window).
    if (!this.herdr && !c.mod && !this.tabs?.length && !c.list.length && sigs.length === 0) {
      // The wide rail names it already.
      if (p.wide) return div();
      return div()
        .w(300)
        .flex()
        .when(p.side === "right", (el) => el.justify_end())
        .when(p.fit !== "end", (el) => el.pt(14))
        .child(
          div()
            .px(10)
            .py(5)
            .rounded(8)
            .bg(t.column)
            .border(1)
            .border_color(t.border)
            .text_size(13)
            .font_weight(600)
            .text_color(t.fg)
            .child(p.name),
        );
    }
    const body = this.herdr
      ? this.herdrBody(t)
      : c.mod
      ? this.framed(c.mod, Mod(c.mod, "content", JSON.stringify(c.item ? { place: "popover", size: "card", width: 276, height: 0 } : { place: "popover", size: "card", width: 276, height: 0, app: p.bundle, name: p.name, window: c.window ?? null })), t)
      : this.tabs?.length
        ? this.rows(this.tabs, (x, t) => this.tabRow(x, t), t)
        : this.rows(this.listed(c.list), (x, t) => this.windowRow(x, t, this.front(c.list)), t);
    // The title (and a window's own, when the preview shows one), and how
    // many windows or tabs; a card drawn by a mod says what matters itself.
    const title = p.item ? modTitle(p.item) : p.name;
    const shown = c.window?.title?.trim();
    const hint = this.herdr ? agentHint(JSON.parse(this.agents)) : c.mod ? null : hintFor(this.tabs, c.list.length);
    const header = div()
      .id("title")
      .h(28)
      .px(8)
      .flex()
      .items_center()
      .gap(8)
      .rounded(6)
      .text_size(13)
      .when(!p.item, (el) =>
        el.hover((st) => st.bg(t.tile)).on_click((_e, cx) => {
          cx.stop_propagation();
          this.openApp();
        }),
      )
      .child(
        div()
          .flex_1()
          .min_w(0)
          .flex()
          .gap(4)
          .child(div().flex_none().font_weight(600).text_color(t.fg).child(title))
          .when(Boolean(shown) && shown !== title, (el) => el.child(div().flex_none().text_color(t.dim).child("·")).child(div().min_w(0).truncate().text_color(t.muted).child(shown ?? ""))),
      )
      .when(Boolean(hint), (el) => el.child(div().flex_none().text_size(11).text_color(t.muted).child(hint ?? "")));
    // The `popover` surface's look (yours over its mod.json): its radius
    // and edge, solid.
    const look = surface("popover") ?? { radius: 14, edge: true };
    return v_flex()
      .w(300)
      .p(12)
      .gap(8)
      .rounded(look.radius)
      .bg(t.column)
      .when(look.edge, (el) => el.border(1).border_color(t.border))
      .child(header)
      .when(sigs.length > 0, (el) => el.child(v_flex().children(sigs.map((x) => this.signalRow(x, t)))).child(div().h(1).mx(8).bg(t.border)))
      .child(body);
  }
}
