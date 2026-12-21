// Menu Bar: the menu bar's items (macOS 27). It draws a band: the items
// you keep (`keep`), each a small icon, then a "more" icon with the rest;
// as a bar of its own on the menu bar, over the items macOS draws there
// (`place` "bar", a surface Managr opens with `bar` in its props), or in
// the rail ("rail"). A kept icon shows its menu in a card (or is pressed
// when it has none); "more" opens the card listing the rest. Its card
// lists items; an item with a menu shows its entries, and an entry runs
// without the real menu showing. An item without a menu is pressed.
// Its `routes` give an item another mod: `icon` draws it in the band,
// `card` takes its card (with "Open … menu…" under it for the real one).
import { View, div, svg, image } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { Mod } from "managr-ui";
import { route, theme, props, settings, setSetting, menuBarItems, menuBarDrawn, pressItem, itemMenu, runMenuEntry, appIcon, closeWindow, share, shared, battery, wifiName, openAccessibilitySettings, openPreferences, menuBarHiding, restartApp, openSurface, openSurfaceKey, describeItems, screens, pointer, setFrame, setVisible, ignoreMouse, overMenuBar, menuBar, appMenus, log } from "managr";
import { rows, label, fingerprint, symbol, titleParts, bandLine, describable, withDescriptions } from "./entries.js";
import { keyOf, routeNames, split, setKept, remember, due, bandSize, popFrame, tagFrame, TAG_WIDTH, EVERY, isKept, ghosts, needsFile, notManagr } from "./band.js";
import { placeOf, barHeight, barMetrics, barWidth, barOnMenuBar, cardBelow, tagBelow, pathDown, inside, BAR_PAD, MENU_BAR } from "./bar.js";

// The error when Managr (or your copy's helper) lacks Accessibility: "Allow … in Privacy & Security".
const needsAccess = (error) => Boolean(error) && /Privacy & Security/.test(error);

// What Managr hides in the menu bar for the band; never fails.
const hiding = () => {
  try {
    return menuBarHiding() ?? {};
  } catch {
    return {};
  }
};

// What describer mods say about the items; never fails.
const described = (items) => {
  try {
    return describeItems(items.map(describable));
  } catch {
    return [];
  }
};

// The mod the routes give an item ("menuBarIcon" or "menuBarCard"), or
// null; never fails.
const routed = (item, place) => {
  try {
    return route(routeNames(item), place) ?? null;
  } catch {
    return null;
  }
};

// What a routed mod is told about its item.
const about = (item) => describable(item);

// A routed icon in the wide rail: this much wider than a glyph, for what
// it draws beside the icon (the Wi-Fi mod's rates).
const WIDE_EXTRA = 44;

// How long the pointer rests on a band icon before its name shows.
const HOVER = 150;

// The bar on the menu bar: a rounded rectangle, not a capsule.
const BAR_RADIUS = 7;
// A wide band's row height: room for a 16 pt icon and a line of text.
const WIDE_ROW = 28;
// The wide band's More line.
const MORE_ROW = 20;

export default class MenuBar extends View {
  init(_props, cx) {
    this.items = [];
    this.seen = "";
    this.error = null;
    this.chosen = null; // { item, menu }
    this.open = new Set();
    this.busy = false; // a refresh is running
    this.last = 0; // when the last refresh started
    this.failed = null; // a note when an entry didn't run
    // The bar: Managr opens this mod in a window of its own at launch.
    this.bar = props().place === "surface" && Boolean(props().bar);
    this.band = props().place === "rail" || this.bar;
    if (this.band) {
      // Apple's items Managr hid, as last seen (they're gone from Accessibility).
      try {
        this.items = JSON.parse(localStorage.getItem("ghosts") ?? "[]");
      } catch {}
      if (this.bar) {
        // Places itself often, as the rail does.
        cx.timer.every(33, (cx) => this.watchBar(cx));
        this.watchBar(cx);
      }
      // Tells the rail this item draws a band: it sizes and handles its own icons.
      else share("band:menubar", true);
      cx.timer.every(250, (cx) => this.tickBand(cx));
      this.tickBand(cx);
      return;
    }
    // A card: what the band asked for (an item, or the rest).
    this.pick = shared("menubar-pick");
    if (this.pick && Date.now() - this.pick.at > 5000) this.pick = null;
    this.fromBand(cx) || this.refresh(cx);
    this.picked(cx);
    cx.timer.every(250, (cx) => {
      const pick = shared("menubar-pick");
      if (pick?.at !== this.pick?.at) {
        this.pick = pick;
        this.picked(cx);
      }
      if (!this.fromBand(cx) && due(this.last, Date.now(), this.busy)) this.refresh(cx);
    });
  }

  // The band: reads while it shows; redraws when what it lights changes.
  tickBand(cx) {
    const lit = shared("lit") === "menubar" ? shared("menubar-pick")?.key ?? null : null;
    if (lit !== this.lit) {
      this.lit = lit;
      cx.notify();
    }
    if (!this.active()) return;
    if (due(this.last, Date.now(), this.busy)) this.refresh(cx);
  }

  // Whether this copy shows: the bar while `place` is "bar" (and the mod
  // is on); the rail's band while it's "rail" and the rail shows.
  active() {
    const s = settings();
    if (this.bar) return placeOf(s) === "bar" && s.enabled !== false;
    return placeOf(s) === "rail" && !settings("rail").hidden;
  }

  // The bar: shown or hidden by `place` and with the menu bar (not in a
  // full-screen app's space, or while the menu bar hides itself), on the
  // main screen's menu bar from its leftmost item to the screen's right
  // edge (never over the front app's menus). Clicks pass through it while
  // Managr clicks an item under it.
  watchBar(cx) {
    const now = Date.now();
    // The menu bar's state and the front app's menus, a few times a second.
    if (now - (this.barRead ?? 0) >= 250) {
      this.barRead = now;
      this.menuBar = menuBar() ?? null;
      if (this.barShown && now - (this.menusRead ?? 0) >= 1000) this.readMenus(cx);
    }
    // No menu bar listed at all: shown, as if it were.
    const on = this.active() && this.menuBar?.shown !== false;
    if (on !== this.barShown) {
      this.barShown = on;
      setVisible(on);
      // Hidden, it forgets where it was and the front app's menus: shown
      // again, it reads them afresh and sets its frame and level again.
      if (!on) {
        this.placedFor = null;
        this.menus = null;
        this.drawn = null;
        this.menusRead = 0;
      }
      cx.notify();
    }
    if (!on) return;
    const main = screens().find((x) => x.main);
    // No screen to place it on yet: its window lets every click through.
    if (!main) {
      if (this.through !== true) {
        this.through = true;
        ignoreMouse(true);
      }
      return;
    }
    const m = barMetrics(barHeight(main, this.menuBar));
    const content = barWidth(this.barCells(m).map((c) => c.w));
    const { frame, short } = barOnMenuBar({ screen: main, height: m.height, pill: m.pill, items: this.items, drawn: this.drawn, menus: this.menus, content });
    if (short !== this.short) {
      this.short = short;
      if (short) log(`the bar stops short of ${this.menus?.bundle ?? "the front app"}'s menus, at x ${frame.x}: covering every menu bar item would reach them`);
    }
    const key = JSON.stringify(frame);
    if (key !== this.placedFor) {
      this.placedFor = key;
      // On the menu bar, over its items (under their menus): set once
      // placed, since Managr sets every surface's level as it opens.
      overMenuBar(true);
      this.metrics = m;
      this.barAt = frame;
      this.window = frame;
      setFrame(frame);
      cx.notify();
    }
    const p = pointer();
    const through = !inside(p, frame) || Boolean(p.synthetic) || (this.pressing ?? 0) > 0 || (this.holdUntil ?? 0) > now;
    if (through !== this.through) {
      this.through = through;
      ignoreMouse(through);
    }
  }

  // Reads the front app's menus, which the bar never covers.
  readMenus(cx) {
    if (this.menusBusy) return;
    this.menusBusy = true;
    this.menusRead = Date.now();
    cx.spawn(async (cx) => {
      try {
        const menus = (await appMenus()) ?? null;
        // All that's drawn in the menu bar's items, Managr's own and
        // unlisted ones too: the bar reaches over it.
        let drawn = null;
        try {
          drawn = (await menuBarDrawn()) ?? null;
        } catch {}
        if (JSON.stringify([menus, drawn]) !== JSON.stringify([this.menus, this.drawn])) {
          this.menus = menus;
          this.drawn = drawn;
          cx.notify();
        }
      } catch {
        // Without Accessibility (the bar's note says so): not another
        // app's menus.
        if (this.menus) {
          this.menus = null;
          cx.notify();
        }
      } finally {
        this.menusBusy = false;
      }
    });
  }

  // Presses an item under the bar: clicks pass through the bar until it's
  // done, or the click lands on the bar.
  async pressUnder(id) {
    if (!this.bar) return pressItem(id);
    this.pressing = (this.pressing ?? 0) + 1;
    this.through = true;
    ignoreMouse(true);
    try {
      return await pressItem(id);
    } finally {
      // The last press done: half a second more for its click.
      this.pressing--;
      if (this.pressing === 0) this.holdUntil = Date.now() + 500;
    }
  }

  // A card takes the band's last read while it's fresh, instead of its own.
  fromBand(cx) {
    const s = shared("menubar-items");
    if (!s || Date.now() - s.at > 2 * EVERY) return false;
    if (s.at !== this.bandAt) {
      this.bandAt = s.at;
      this.items = s.items;
      this.error = s.error;
      this.battery = s.battery;
      this.network = s.network;
      this.hiding = s.hiding;
      cx.notify();
    }
    return true;
  }

  // The card opened for one item: its menu (or, from a right-click, just
  // the item, to keep or move).
  picked(cx) {
    const pick = this.pick;
    if (!pick || Date.now() - pick.at > 5000) return;
    if (pick.item) this.choose(pick.item, cx, !pick.manage, Boolean(pick.manage));
    else {
      this.chosen = null;
      cx.notify();
    }
  }

  refresh(cx) {
    if (this.busy) return;
    this.last = Date.now();
    // Waiting on Accessibility: each try starts a new helper, so try less often.
    if (needsAccess(this.error) && (this.waits = (this.waits ?? 0) + 1) % 5 !== 0) return;
    this.busy = true;
    cx.spawn(async (cx) => {
      try {
        // The battery, read once per refresh (not while drawing).
        this.battery = battery();
        // The Wi-Fi network's name, once per refresh too (null without Location).
        // Only with Wi-Fi in the band: asking is what brings Location's prompt.
        const wifi = split(this.items, settings().keep).kept.some((i) => /menuextra\.wifi/.test(String(i.bundle)));
        this.network = wifi ? await wifiName().catch(() => null) : null;
        // What Managr hides in the menu bar (hide_in_menu_bar) stays listed.
        this.hiding = hiding();
        const hidden = new Set(this.hiding.hidden ?? []);
        // Items folded away a moment ago still count (macOS 27.2).
        const seen = remember(notManagr(this.items), notManagr(await menuBarItems()), Date.now(), undefined, (i) => hidden.has(i.bundle));
        // Describer mods' short lines for the items they know (OneDrive's "Synced").
        const list = withDescriptions(seen, described(seen));
        // The kept items' icon routes, read here (not while drawing).
        if (this.band) this.icons = Object.fromEntries(split(list, settings().keep).kept.map((i) => [i.id, routed(i, "menuBarIcon")]).filter(([, m]) => m));
        if (this.band) {
          try {
            localStorage.setItem("ghosts", JSON.stringify(ghosts(list)));
          } catch {}
        }
        // The battery's level counts too: its item's title never changes.
        const now = fingerprint(list) + JSON.stringify(this.battery) + (this.network ?? "") + JSON.stringify(this.hiding.restart ?? []) + (props().wide ? new Date().getMinutes() : "") + JSON.stringify(this.icons ?? {});
        // Kept every time, so each item's last-seen time stays fresh.
        this.items = list;
        if (now !== this.seen || this.error || this.hiding.error !== this.hidingError) {
          this.hidingError = this.hiding.error;
          this.seen = now;
          this.error = null;
          cx.notify();
        }
      } catch (e) {
        this.error = String(e?.message ?? e);
        cx.notify();
      } finally {
        this.busy = false;
        if (this.band) share("menubar-items", { items: this.items, error: this.error, battery: this.battery, network: this.network, hiding: this.hiding, at: Date.now() });
      }
    });
  }

  // Keeps an item in the band, or moves it to More.
  keep(item, on, cx) {
    try {
      setSetting("keep", setKept(settings().keep, item, on));
    } catch (e) {
      this.failed = String(e?.message ?? e);
    }
    cx.notify();
  }

  // Where a band icon is on screen, from its bounds in the rail's window
  // (or the bar's).
  anchor(bounds) {
    const frame = this.bar ? this.window : props().frame;
    if (!bounds || !frame) return null;
    const at = { x: frame.x + bounds.x, y: frame.y + bounds.y, width: bounds.width, height: bounds.height };
    // Wide, the row runs to the rail's edge: the card opens past it, and the
    // pointer crosses the row's text on its way there.
    const p = props();
    if (!this.bar && p.wide && p.side !== "bottom") {
      const left = p.side === "left";
      const edge = left ? frame.x + frame.width : frame.x;
      return left ? { ...at, width: edge - at.x } : { ...at, x: edge, width: at.x + at.width - edge };
    }
    return at;
  }

  // The card, beside a band icon, for `pick` (an item, or the rest).
  card(key, pick) {
    const anchor = this.anchor(this.at?.[key]);
    if (!anchor) return;
    this.pending = null;
    const visible = screens().find((x) => x.main)?.visible;
    if (this.bar && !visible) return;
    // Under the bar, the card opens below its icon; by the rail, beside it.
    const side = this.bar ? "top" : props().side;
    const { frame: at, fit } = this.bar ? cardBelow(anchor, visible) : popFrame(anchor, side);
    share("menubar-pick", { ...pick, key, at: Date.now() });
    share("lit", "menubar");
    // The way from the icon to its card (straight off the rail, or down
    // from the bar), where other icons let the pointer pass without taking
    // over.
    const far = 100000;
    const path = this.bar
      ? pathDown(anchor, far)
      : side === "bottom"
        ? { x: anchor.x, y: anchor.y + anchor.height - far, width: anchor.width, height: far }
        : side === "left"
          ? { x: anchor.x, y: anchor.y, width: far, height: anchor.height }
          : { x: anchor.x + anchor.width - far, y: anchor.y, width: far, height: anchor.height };
    share("aim", { mod: "popover", path });
    openSurface("popover", { frame: at, key: "popover", fit, props: { item: "menubar", anchor, at, fit, side } });
  }

  // A kept icon clicked: its menu in the card, or pressed if it has none.
  pressKept(item, key, cx) {
    cx.spawn(async (cx) => {
      try {
        // A card mod for it, or its menu.
        if (routed(item, "menuBarCard") || (await itemMenu(item.id))) this.card(key, { item });
        else await this.pressUnder(item.id);
      } catch (e) {
        this.error = String(e?.message ?? e);
        cx.notify();
      }
    });
  }

  // Resting on a band icon: its name (and state) in a tag, unless a card is open.
  hover(key, title, bounds, cx) {
    if (!bounds) return;
    this.at = { ...this.at, [key]: bounds };
    if (this.pending === key) return;
    this.pending = key;
    cx.timer.after(HOVER, () => {
      // Any card open under "popover" (the menu bar's own card is a mod there,
      // not "popover") keeps the tag away, or the tag would replace it.
      if (this.pending !== key || openSurfaceKey("popover")) return;
      const anchor = this.anchor(bounds);
      if (!anchor) return;
      // Under the bar: below the icon, right-aligned to it.
      if (this.bar) return openSurface("tag", { frame: tagBelow(anchor), key: "popover", fit: "start", props: { ...title, anchor, side: "right", width: TAG_WIDTH } });
      const side = props().side;
      openSurface("tag", { frame: tagFrame(anchor, side), key: "popover", fit: side === "bottom" ? "end" : "center", props: { ...title, anchor, side, width: TAG_WIDTH } });
    });
  }

  done() {
    share("lit", null);
    closeWindow();
  }

  // An item picked: its card mod (routes), unless `plain`; else its menu,
  // or pressed when it has none (and `press`).
  choose(item, cx, press = true, plain = false) {
    const card = plain ? null : routed(item, "menuBarCard");
    if (card) {
      this.chosen = { item, card };
      this.failed = null;
      cx.notify();
      return;
    }
    cx.spawn(async (cx) => {
      try {
        const menu = await itemMenu(item.id);
        if (menu || !press) {
          this.chosen = { item, menu: menu ?? [] };
          this.open = new Set();
          this.failed = null;
          cx.notify();
        } else if (await pressItem(item.id)) {
          this.done();
        } else {
          this.error = "Couldn't open that. Try again in a moment.";
          cx.notify();
        }
      } catch (e) {
        this.error = String(e?.message ?? e);
        cx.notify();
      }
    });
  }

  run(path, cx) {
    const id = this.chosen.item.id;
    cx.spawn(async (cx) => {
      let ok = false;
      try {
        ok = await runMenuEntry(id, path);
      } catch {}
      if (ok) return this.done();
      this.failed = "Couldn't run that. Try again in a moment.";
      cx.notify();
    });
  }

  row(id, t) {
    return div().id(id).h(28).px(12).mx(4).rounded(6).flex().items_center().gap(8).text_size(13).text_color(t.fg);
  }

  // Apple's item as a symbol, with the facts read at the last refresh.
  symbol(item) {
    return symbol(item, item.bundle?.includes("battery") ? this.battery : null, this.network);
  }

  // An item's icon: Apple's as a symbol showing its state, others their app's.
  icon(item, t, size = 14) {
    const sym = this.symbol(item);
    if (sym) return svg(`icons/${sym.icon}.svg`).size(size).text_color(t.fg);
    const big = Math.round((size * 8) / 7);
    const path = item.bundle ? appIcon(item.bundle, big) : null;
    return path ? image(path).size(big) : svg("icons/panel-top.svg").size(size).text_color(t.muted);
  }

  // Whether an item is kept in the band.
  kept(item) {
    return isKept(this.items, settings().keep, item);
  }

  // A row's pin: keeps the item in the bar (or the rail), or moves it back to More.
  pin(item, t) {
    const on = this.kept(item);
    return div()
      .id(`pin-${item.id}`)
      .flex_none()
      .size(20)
      .rounded(4)
      .flex()
      .items_center()
      .justify_center()
      .hover((s) => s.bg(t.tile))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        this.keep(item, !on, cx);
      })
      .child(svg(`icons/${on ? "pin-off" : "pin"}.svg`).size(12).text_color(t.muted));
  }

  itemRow(item, t) {
    return this.row(`item-${item.id}`, t)
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => this.choose(item, cx))
      // Right-click keeps it in the bar or the rail (or moves it to More).
      .on_mouse_down("right", (_e, cx) => {
        cx.stop_propagation();
        this.keep(item, !this.kept(item), cx);
      })
      .child(this.icon(item, t))
      .child(this.name(item, t))
      .child(this.pin(item, t));
  }

  // One small icon in the band: lit on hover and while its card is open.
  // `size` is a square's side, or { w, h } (More's short cell).
  cell(key, face, tip, onClick, onRight, size, t) {
    const { w, h } = typeof size === "number" ? { w: size, h: size } : size;
    return div()
      .id(`band-${key}`)
      .relative()
      .w(w)
      .h(h)
      .flex_none()
      .flex()
      .items_center()
      .justify_center()
      .child(
        div()
          .absolute()
          .top(h * 0.1)
          .left(w * 0.1)
          .w(w * 0.8)
          .h(h * 0.8)
          .rounded(Math.min(w, h) * 0.175)
          .when(this.lit === key, (el) => el.bg(t.tile))
          .hover((st) => st.bg(t.tile)),
      )
      .on_mouse_move((e, cx) => this.hover(key, tip, e.bounds, cx))
      .on_hover((h) => {
        if (!h && this.pending === key) this.pending = null;
      })
      .on_click((_e, cx) => {
        cx.stop_propagation();
        onClick(cx);
      })
      .when(Boolean(onRight), (el) =>
        el.on_mouse_down("right", (_e, cx) => {
          cx.stop_propagation();
          onRight(cx);
        }),
      )
      .child(face);
  }

  // The band in the rail: kept items, then More for the rest.
  // Sized outright (bandSize), so the rail lays it out like its other sets.
  renderBand(t, p) {
    // Wide, rows of text: a compact row, not an app icon's square.
    const glyph = p.wide && p.room ? WIDE_ROW : p.width;
    const g = p.wide && p.room ? 0 : Math.round(glyph / 20);
    const flat = p.side === "bottom";
    const wrap = p.small === "wrap";
    const k = p.wide && p.room ? 1 : glyph / 40;
    const sz = Math.round(16 * k);
    const cells = [];
    // Each cell's length along the rail, as a share of a glyph (bandSize).
    const sizes = [];
    // Without Accessibility there's nothing to show: only the warning.
    // Hiding not allowed yet is only a note after the items.
    if (needsAccess(this.error)) {
      cells.push(this.cell("access", svg("icons/triangle-alert.svg").size(sz).text_color(t.alert), { title: "Menu Bar needs access" }, () => this.card("access", {}), null, glyph, t));
      sizes.push(1);
    } else {
      const { kept, rest } = split(this.items, settings().keep);
      for (const item of kept) {
        const key = keyOf(item);
        const sym = this.symbol(item);
        const tip = this.tip(item);
        // A routed icon mod draws its face (wide, with room beside it).
        const mod = this.icons?.[item.id];
        const box = mod && p.wide && p.room ? { w: glyph + WIDE_EXTRA, h: glyph } : { w: glyph, h: glyph };
        const face = mod
          ? Mod(mod, `menubar-icon-${key}`, JSON.stringify({ place: "menubar", size: sz, width: box.w, height: box.h, side: p.side, wide: Boolean(p.wide && p.room), item: about(item) }))
          : this.icon(item, t, sz);
        const cell = this.cell(key, face, tip, (cx) => this.pressKept(item, key, cx), () => this.card(key, { item, manage: true }), mod ? box : glyph, t);
        cells.push(p.wide ? this.wideRow(cell, bandLine(item, sym), t) : cell);
        sizes.push(1);
      }
      // More: short. Wide, a 20 pt line of text; else half a glyph along the rail.
      if (p.wide && p.room) {
        cells.push(this.moreRow(t));
        sizes.push(MORE_ROW / glyph);
      } else {
        const short = flat ? { w: glyph / 2, h: glyph } : { w: glyph, h: glyph / 2 };
        const more = svg("icons/ellipsis.svg").size(sz).text_color(t.muted);
        cells.push(this.cell("more", more, { title: "More menu bar items", hint: null }, () => this.card("more", {}), null, short, t));
        sizes.push(0.5);
      }
      if (needsFile(this.hiding?.error)) {
        cells.push(this.cell("access", svg("icons/triangle-alert.svg").size(sz).text_color(t.muted), { title: "Hiding menu bar icons needs one more step", hint: "Preferences › Permissions" }, () => this.card("access", {}), null, glyph, t));
        sizes.push(1);
      }
    }
    // Wide: each icon with its name and state beside it, a row per item.
    if (p.wide && p.room) {
      return v_flex().id("menubar").flex_none().w(p.room).h(bandSize(sizes, glyph, g).length).gap(g).children(cells);
    }
    const size = bandSize(sizes, glyph, g, wrap);
    const lines = [];
    if (wrap) for (let i = 0; i < cells.length; i += 2) lines.push((flat ? v_flex() : h_flex()).gap(g).children(cells.slice(i, i + 2)));
    const body = (flat ? h_flex() : v_flex()).id("menubar").flex_none().gap(g).items_start().children(wrap ? lines : cells);
    return flat ? body.w(size.length).h(size.across) : body.h(size.length).w(size.across);
  }

  // What a band icon's hover tag says: the item's name and state.
  tip(item) {
    const sym = this.symbol(item);
    return { title: sym ? sym.name : label(item), hint: (sym ? sym.state : titleParts(item).state) || null };
  }

  // The bar's cells, left to right, each `w` wide (metrics `m`): More, a
  // divider, then the kept items; without Accessibility only the warning;
  // with hiding waiting on its file, a note at the end.
  barCells(m) {
    if (needsAccess(this.error)) return [{ key: "access", w: m.cell, alert: true }];
    const kept = split(this.items, settings().keep).kept.map((item) => ({ key: keyOf(item), item, w: m.cell }));
    const out = [{ key: "more", w: m.more }];
    if (kept.length) out.push({ key: "divider", w: m.divider }, ...kept);
    if (needsFile(this.hiding?.error)) out.push({ key: "access", w: m.cell });
    return out;
  }

  // One of the bar's cells: as tall as the bar.
  barCell(c, m, t) {
    const box = { w: c.w, h: m.pill };
    if (c.key === "divider") return div().id("bar-divider").flex_none().w(c.w).h(box.h).flex().items_center().justify_center().child(div().w(1).h(Math.round(m.glyph * 0.75)).bg(t.border));
    if (c.key === "more") return this.cell("more", svg("icons/ellipsis.svg").size(m.glyph).text_color(t.muted), { title: "More menu bar items", hint: null }, () => this.card("more", {}), null, box, t);
    if (!c.item) {
      const tip = c.alert ? { title: "Menu Bar needs access" } : { title: "Hiding menu bar icons needs one more step", hint: "Preferences › Permissions" };
      return this.cell("access", svg("icons/triangle-alert.svg").size(m.glyph).text_color(c.alert ? t.alert : t.muted), tip, () => this.card("access", {}), null, box, t);
    }
    const { item, key } = c;
    const mod = this.icons?.[item.id];
    const face = mod
      ? Mod(mod, `menubar-icon-${key}`, JSON.stringify({ place: "menubar", size: m.glyph, width: box.w, height: box.h, side: "top", wide: false, item: about(item) }))
      : this.icon(item, t, m.glyph);
    return this.cell(key, face, this.tip(item), (cx) => this.pressKept(item, key, cx), () => this.card(key, { item, manage: true }), box, t);
  }

  // The bar: a rounded rectangle centred in the menu bar's height, in the
  // rail's colors with its edge and no shadow; More at its left end, then
  // the kept items. The window is the bar, so clicks beside it reach the
  // menu bar.
  renderBar(t) {
    const frame = this.barAt;
    if (!this.barShown || !frame) return div().size_full();
    const m = this.metrics ?? barMetrics(MENU_BAR);
    return div()
      .size_full()
      .child(
        h_flex()
          .id("bar")
          .flex_none()
          .w(frame.width)
          .h(frame.height)
          .px(BAR_PAD)
          .items_center()
          .justify_start()
          .overflow_hidden()
          .rounded(BAR_RADIUS)
          .bg(t.rail)
          .border_1()
          .border_color(t.border)
          // Room the bar covers beyond what it holds goes after the divider,
          // so More stays at the left end and the kept items at the right.
          .children(this.barCells(m).flatMap((c) => (c.key === "divider" ? [this.barCell(c, m, t), div().flex_1()] : [this.barCell(c, m, t)]))),
      );
  }

  // The wide band's More: a short line of muted text, all of it clickable.
  moreRow(t) {
    return div()
      .id("band-more")
      .w_full()
      .h(MORE_ROW)
      .flex()
      .items_center()
      .px(6)
      .rounded(4)
      .text_size(12)
      .text_color(t.muted)
      .when(this.lit === "more", (el) => el.bg(t.tile))
      .hover((st) => st.bg(t.tile))
      // Where it is, for the card to open beside it.
      .on_mouse_move((e) => {
        if (e.bounds) this.at = { ...this.at, more: e.bounds };
      })
      .on_click((_e, cx) => {
        cx.stop_propagation();
        this.card("more", {});
      })
      .child("More…");
  }

  // A wide band's row: the icon, then its name and (muted) state.
  wideRow(cell, line, t) {
    // One line: the name, then its state muted after it.
    return h_flex()
      .w_full()
      .items_center()
      .gap(8)
      .child(cell)
      .child(div().min_w(0).flex_none().max_w(110).truncate().text_size(13).text_color(t.fg).child(line.name))
      .when(Boolean(line.state), (el) => el.child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.muted).child(line.state)));
  }

  // The item's name, with Apple's items' state ("82%") muted after it.
  name(item, t, color = t.fg) {
    const sym = this.symbol(item);
    return div()
      .flex_1()
      .min_w(0)
      .flex()
      .gap(6)
      .child(div().min_w(0).truncate().text_color(color).child(sym ? sym.name : label(item)))
      .when(Boolean(sym ? sym.state : titleParts(item).state), (el) => el.child(div().min_w(0).truncate().text_color(t.muted).child(sym ? sym.state : titleParts(item).state)));
  }

  entryRow(r, t) {
    if (r.separator) return div().h(1).mx(12).my(4).bg(t.border);
    return this.row(`entry-${r.key}`, t)
      .pl(12 + r.depth * 14)
      .text_color(r.enabled ? t.fg : t.dim)
      .when(r.enabled, (el) => el.hover((s) => s.bg(t.border)))
      .on_click((_e, cx) => {
        if (!r.enabled) return;
        if (r.submenu) {
          if (this.open.has(r.key)) this.open.delete(r.key);
          else this.open.add(r.key);
          cx.notify();
        } else {
          this.run(r.path, cx);
        }
      })
      .child(div().w(12).text_color(t.muted).child(r.checked ? "✓" : ""))
      .child(div().flex_1().min_w(0).truncate().child(r.title))
      .when(r.submenu, (el) => el.child(div().text_color(t.dim).child(r.open ? "▾" : "▸")));
  }

  // An item's card mod (routes), with a way back to the list and, under
  // it, the item's own menu (or a press, without one).
  routedCard({ item, card }, t) {
    const sym = this.symbol(item);
    const name = sym ? sym.name : label(item);
    return v_flex()
      .py(2)
      .child(
        this.row("back", t)
          .hover((s) => s.bg(t.border))
          .on_click((_e, cx) => {
            this.chosen = null;
            cx.notify();
          })
          .child(div().text_color(t.muted).child("‹"))
          .child(div().flex_1().text_color(t.muted).child("All menu bar items")),
      )
      .child(Mod(card, `menubar-card-${keyOf(item)}`, JSON.stringify({ place: "popover", size: "card", width: 276, height: 0, item: about(item) })))
      .child(div().h(1).mx(12).my(4).bg(t.border))
      .child(
        this.row("open-menu", t)
          .hover((s) => s.bg(t.border))
          .on_click((_e, cx) => this.choose(item, cx, true, true))
          .child(div().flex_1().truncate().child(`Open ${name} menu…`)),
      );
  }

  // Quits an app politely and opens it again, only when asked.
  restart(app, cx) {
    if (this.restarting) return;
    this.restarting = app.bundle;
    this.restartNote = null;
    cx.notify();
    cx.spawn(async (cx) => {
      try {
        await restartApp(app.bundle);
      } catch (e) {
        this.restartNote = String(e?.message ?? e);
      }
      this.restarting = null;
      cx.notify();
    });
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.renderBand(t, p);
    if (this.bar) return this.renderBar(t);
    const note = (text) => div().px(16).py(6).text_size(12).text_color(t.dim).child(text);
    if (this.chosen?.card) return this.routedCard(this.chosen, t);
    if (this.chosen) {
      const { item, menu } = this.chosen;
      return v_flex()
        .py(2)
        .child(
          this.row("back", t)
            .hover((s) => s.bg(t.border))
            .on_click((_e, cx) => {
              this.chosen = null;
              this.failed = null;
              cx.notify();
            })
            .child(div().text_color(t.muted).child("‹"))
            .child(this.icon(item, t))
            .child(this.name(item, t, t.muted)),
        )
        .child(
          this.row("keep", t)
            .hover((s) => s.bg(t.border))
            .on_click((_e, cx) => this.keep(item, !this.kept(item), cx))
            .child(svg(`icons/${this.kept(item) ? "pin-off" : "pin"}.svg`).size(14).text_color(t.muted))
            .child(div().flex_1().text_color(t.muted).child(this.kept(item) ? "Move to More" : placeOf(settings()) === "rail" ? "Keep in the Rail" : "Keep in the Bar")),
        )
        .child(div().h(1).mx(12).my(4).bg(t.border))
        .when(Boolean(this.failed), (el) => el.child(note(this.failed)))
        .children(rows(menu, this.open).map((r) => this.entryRow(r, t)))
        .when(menu.length === 0, (el) => el.child(note("The menu is empty.")));
    }
    return v_flex()
      .py(2)
      .when(Boolean(this.error) && !needsAccess(this.error), (el) => el.child(note(this.error)))
      .when(needsAccess(this.error), (el) =>
        el.child(note(`${this.error} It's under recently requested.`)).child(
          this.row("open-settings", t)
            .hover((s) => s.bg(t.border))
            .on_click(() => openAccessibilitySettings())
            .child(svg("icons/settings.svg").size(14).text_color(t.fg))
            .child(div().flex_1().child("Open Settings")),
        ),
      )
      .when(!needsAccess(this.error) && needsFile(this.hiding?.error), (el) =>
        el.child(note("To hide menu bar items here instead, allow the menu bar's settings file in Managr Preferences › Permissions, or set Hide in Menu Bar to off.")).child(
          this.row("open-permissions", t)
            .hover((s) => s.bg(t.border))
            .on_click(() => openPreferences())
            .child(svg("icons/settings.svg").size(14).text_color(t.fg))
            .child(div().flex_1().child("Open Preferences")),
        ),
      )
      .when(Boolean(this.restartNote), (el) => el.child(note(this.restartNote)))
      .children(
        (this.hiding?.restart ?? []).flatMap((app) => [
          note(`${app.name} hides its icon after it restarts.`),
          this.row(`restart-${app.bundle}`, t)
            .hover((s) => s.bg(t.border))
            .on_click((_e, cx) => this.restart(app, cx))
            .child(svg("icons/rotate-cw.svg").size(14).text_color(t.fg))
            .child(div().flex_1().child(this.restarting === app.bundle ? `Restarting ${app.name}…` : `Restart ${app.name}`)),
        ]),
      )
      .when(!this.error && this.items.length === 0, (el) => el.child(note("No menu bar items (they need macOS 27).")))
      // From the band's More: only the items it doesn't show.
      .children((this.pick?.key === "more" ? split(this.items, settings().keep).rest : this.items).map((i) => this.itemRow(i, t)));
  }
}
