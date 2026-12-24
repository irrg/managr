// Popover: an app's popover as a container mod, opened by apps on
// hover. It shows the mod the popover routes give the app (music,
// calendar, the window preview…) or, with none, the app's tabs (a browser)
// or windows to pick from. Its window fits what it draws (openSurface's
// `fit`), and it closes itself when the pointer leaves both it and the icon.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { card, section, row, badge, iconButton, typeset, popsOut } from "managr/ui";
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

// The width a card's mod gets: the card's, less its padding.
const inner = () => {
  const c = theme().component.card;
  return c.width - 2 * c.paddingX;
};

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
  // front one's glyph in fg, the others' muted.
  windowRow(w, t, front) {
    const current = isCurrent(w, front);
    const c = t.component;
    return row(w.title || "Untitled", w.elsewhere ?? null, {
      id: `w-${w.window_server_id ?? w.title}`,
      icon: svg("icons/app-window.svg").size(c.icon.size).flex_none().text_color(current ? t.fg : t.muted),
      onClick: (_e, cx) => {
        cx.stop_propagation();
        focus(w);
        closeWindow();
      },
    });
  }

  // An agent (its state, what it's doing, where) or a plain terminal;
  // click shows it in Herdr. Its state is an icon beside its name.
  agentRow(a, t) {
    const c = t.component;
    const look = agentLook(a);
    const sub = a.is_agent ? [a.detail, a.folder].filter(Boolean).join(" · ") : [a.place, a.folder].filter(Boolean).join(" · ");
    return row(a.name, null, {
      id: `a-${a.terminal}`,
      subtitle: sub || null,
      icon: svg(`icons/${look.icon}.svg`).size(c.icon.size).flex_none().text_color(look.tone === "high" ? t.blocked : look.tone === "dim" ? t.dim : t.fg),
      onClick: (_e, cx) => {
        cx.stop_propagation();
        focusPane(a.terminal);
        closeWindow();
      },
    });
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

  // A signal: what it is and its detail, after a badge (alert when it's
  // urgent). Click runs it (its first action); the × hides it until it's
  // sent again.
  signalRow(sig, t) {
    return row(sig.title, null, {
      id: `s-${sig.source}-${sig.id}`,
      subtitle: sig.detail || null,
      icon: badge(true, { kind: sig.urgency === "high" ? "alert" : "quiet" }),
      onClick: (_e, cx) => {
        cx.stop_propagation();
        openSignal(sig.source, sig.id);
        closeWindow();
      },
      action: iconButton("x", {
        id: `x-${sig.source}-${sig.id}`,
        label: "Dismiss",
        onClick: (_e, cx) => {
          cx.stop_propagation();
          dismissSignal(sig.source, sig.id);
        },
      }),
    });
  }

  tabRow(tab, t) {
    return row(tab.title || tab.url || "Untitled", null, {
      id: `t-${tab.window}-${tab.index}`,
      muted: !tab.active,
      onClick: (_e, cx) => {
        cx.stop_propagation();
        focusTab(props().bundle, tab);
        closeWindow();
      },
    });
  }

  // Herdr's card: its Asks panel when something's waiting, then its
  // agents, and the plain terminals in a group of their own.
  herdrBody(t) {
    const list = JSON.parse(this.agents);
    const agentRows = list.filter((a) => a.is_agent).map((a) => this.agentRow(a, t));
    const plain = list.filter((a) => !a.is_agent).map((a) => this.agentRow(a, t));
    const c = t.component;
    return v_flex()
      .gap(c.section.gap)
      .when(asksWaiting(), (el) => el.child(Mod("herdr:asks", "asks", JSON.stringify({ place: "popover", size: "card", width: inner(), height: 0 }))))
      .when(agentRows.length > 0, (el) => el.child(section(...agentRows)))
      .when(plain.length > 0, (el) => el.child(section(...plain)));
  }

  // An item's mod's props. A launchable item (popsOut) gets `popOut`, its
  // name: managr/ui's card() then draws Open as Window at the end of the
  // mod's own title row, which opens its tile and closes this card.
  itemProps(width) {
    const item = props().item;
    return { place: "popover", size: "card", width, height: 0, ...(popsOut(item) ? { popOut: item } : {}) };
  }

  // A mod in the card, in its own box when its surface asks for one
  // (radius and edge; solid, no glass, and no shadow: the design's one
  // shadow is the rail's).
  framed(name, el, t) {
    const look = surface(name);
    if (!look) return el;
    return div()
      .overflow_hidden()
      .rounded(look.radius)
      .bg(t.surface)
      .when(look.edge, (b) => b.border(t.component.line.width).border_color(t.border))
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
    return list.map((w) => ({ ...w, elsewhere: elsewhereOf(w, all) }));
  }

  // Rows in a group, at most MAX_ROWS, then how many more as its note.
  rows(list, make, t) {
    const { shown, more } = capped(list);
    return section(more > 0 ? { note: `${more} more` } : {}, ...shown.map((x) => make(x, t)));
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    const content = this.content;
    const sigs = JSON.parse(this.signals);
    // Nothing to show (no windows, nothing wanting you): only the app's
    // name, as a tag beside the icon (toward it, in this clear window).
    if (!this.herdr && !content.mod && !this.tabs?.length && !content.list.length && sigs.length === 0) {
      return div()
        .w(c.card.width)
        .flex()
        .font_family(t.font)
        .when(p.side === "right", (el) => el.justify_end())
        .child(
          typeset(h_flex(), t.type.headline)
            .min_h(c.row.height)
            .px(c.row.paddingX)
            .rounded(c.menu.radius)
            .bg(t.surface)
            .border(c.line.width)
            .border_color(t.border)
            .text_color(t.fg)
            .child(p.name),
        );
    }
    const width = inner();
    const body = this.herdr
      ? this.herdrBody(t)
      : content.mod
        ? this.framed(content.mod, Mod(content.mod, "content", JSON.stringify(content.item ? this.itemProps(width) : { place: "popover", size: "card", width, height: 0, app: p.bundle, name: p.name, window: content.window ?? null })), t)
        : this.tabs?.length
          ? this.rows(this.tabs, (x, t) => this.tabRow(x, t), t)
          : this.rows(this.listed(content.list), (x, t) => this.windowRow(x, t, this.front(content.list)), t);
    // An app's card: its name (and a window's own title, when the preview
    // shows one) as the title, clickable, and how many windows or tabs as
    // the subtitle. An item's mod draws its own title: the thing itself.
    const title = p.name;
    const shown = content.window?.title?.trim();
    const hint = this.herdr ? agentHint(JSON.parse(this.agents)) : content.mod ? null : hintFor(this.tabs, content.list.length);
    const header = p.item
      ? null
      : v_flex()
          .id("title")
          .min_h(c.row.height)
          .justify_center()
          .px(c.row.paddingX)
          .rounded(c.row.radius)
          .hover((st) => st.bg(t.hover))
          .active((st) => st.bg(t.selected))
          .on_click((_e, cx) => {
            cx.stop_propagation();
            this.openApp();
          })
          .child(
            h_flex()
              .min_w(0)
              .gap(c.row.gap)
              .child(typeset(div(), t.type.headline).flex_none().text_color(t.fg).child(title))
              .when(Boolean(shown) && shown !== title, (el) => el.child(typeset(div(), t.type.body).min_w(0).truncate().text_color(t.muted).child(shown ?? ""))),
          )
          .when(Boolean(hint), (el) => el.child(typeset(div(), t.type.footnote).text_color(t.muted).child(hint ?? "")));
    // The `popover` surface's look (yours over its mod.json): its corners
    // (yours, else the theme's card.radius) and edge, solid.
    const own = settings().surface;
    const look = surface("popover") ?? { edge: true };
    const radius = typeof own?.radius === "number" && own.radius >= 0 ? own.radius : c.card.radius;
    return card(
      header,
      sigs.length > 0 ? section(...sigs.map((x) => this.signalRow(x, t))) : null,
      body,
    )
      .id("popover")
      .rounded(radius)
      .when(!look.edge, (el) => el.border(0));
  }
}
