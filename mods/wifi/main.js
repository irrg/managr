// Wi-Fi: a rail item whose bars show signal strength, and a card (also a
// tile) with the link's details and live rates. Everything is read on this
// Mac through the network and location capabilities, except the public IP:
// one request to Cloudflare (publicIP capability) each time the person
// clicks Show, kept in memory until Hide or the network changes.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props, settings, checking, hasIcon, wifiInfo, wifiName, networkRates, publicIP, shared, share, openPreferences } from "managr";
import { card, section, row, button, iconButton, state, typeset } from "managr/ui";
import { interval, due, seed, askName, linkOf, quality, icon, rate, band, speed, dbm, push, bars, slots, layout, WINDOW_MS, CHART } from "./wifi.js";
import { PUBLIC_HIDDEN, netOf, askPublic, gotPublic, hidePublic, onNet } from "./wifi.js";

// The rate history lives in memory, shared between this mod's copies (the
// rail item stays loaded; a card opening later picks up its history).
// Each copy reads its own rates: networkRates() keeps a reading per copy.
const KEY = "wifi.history";

export default class Wifi extends View {
  init(_props, cx) {
    this.info = null;
    this.name = null;
    this.loaded = false;
    // macOS didn't answer the last read (not the same as Wi-Fi off).
    this.failed = false;
    this.rates = null;
    this.history = [];
    this.last = 0;
    // The public IP: this copy's only, never shared or stored.
    this.pub = PUBLIC_HIDDEN;
    this.seeded = false;
    this.asked = null;
    // In a check, one read of the sample facts (managr check --wait).
    this.read(cx);
    if (checking()) return;
    // Checked each second against the setting as it is now, so a change
    // applies without reloading.
    cx.timer.every(1000, (cx) => {
      if (due(Date.now(), this.last, interval(settings().refresh))) this.read(cx);
    });
  }

  read(cx) {
    this.last = Date.now();
    this.sample();
    cx.spawn(async (cx) => {
      try {
        const info = await wifiInfo();
        // wifiInfo() has the name once Location is allowed; wifiName()
        // asks for Location the first time, and answers in a tile, whose
        // own process has no Location of its own.
        const now = Date.now();
        if (!info) this.name = null;
        else if (info.ssid) this.name = info.ssid;
        else if (askName(props().place, info, this.asked, now)) {
          this.asked = { link: linkOf(info), at: now };
          this.name = await wifiName();
        } else if (this.asked?.link !== linkOf(info)) this.name = null;
        this.info = info;
        this.failed = false;
      } catch (_e) {
        this.info = null;
        this.name = null;
        this.failed = true;
      }
      this.loaded = true;
      // Another network (or none): the public IP no longer holds.
      this.pub = onNet(this.pub, netOf(this.info, this.name));
      cx.notify();
    });
  }

  // Show or Try Again: one request, now. Never from the rail item or a
  // check, and never while one is in flight.
  askPublicIP(cx) {
    if (checking() || props().place === "rail") return;
    const next = askPublic(this.pub, netOf(this.info, this.name));
    if (next === this.pub) return;
    this.pub = next;
    cx.spawn(async (cx) => {
      let answer = null;
      try {
        answer = await publicIP();
      } catch (_e) {
        answer = null;
      }
      this.pub = gotPublic(this.pub, next.n, answer);
      cx.notify();
    });
  }

  // One rates sample. A copy's first starts from the history another copy
  // shared, and shows its rates until this copy has its own (its first
  // reading has nothing to compare with), so a card opens with the last
  // minute already drawn.
  sample() {
    const now = Date.now();
    let r = null;
    try {
      r = networkRates();
    } catch (_e) {
      r = null;
    }
    let base = this.history;
    if (!this.seeded) {
      this.seeded = true;
      const s = seed(shared(KEY), now, interval(settings().refresh));
      base = s.history;
      if (s.rates && (typeof r?.up !== "number" || typeof r?.down !== "number")) {
        this.history = base;
        this.rates = { ...r, up: s.rates.up, down: s.rates.down };
        share(KEY, { at: now, history: this.history, rates: this.rates });
        return;
      }
    }
    this.history = push(base, { at: now, up: r?.up ?? null, down: r?.down ?? null }, now);
    this.rates = r;
    share(KEY, { at: now, history: this.history, rates: r });
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    return this.card(p, t);
  }

  rail(p, t) {
    // Sized from the rail's icon size (a setting; 40 is standard).
    const k = p.height / 40;
    const name = icon(this.info);
    const glyph = hasIcon(name) ? name : "wifi";
    return div()
      .id("wifi")
      .w(p.width)
      .h(p.height)
      .flex()
      .items_center()
      .justify_center()
      .child(svg(`icons/${glyph}.svg`).size(Math.round(t.component.icon.size * k)).text_color(this.info ? t.fg : t.dim));
  }

  // Copy beside an address: the check shows for a moment after a click.
  copyButton(id, text) {
    return iconButton("copy", {
      id,
      label: "Copy",
      flush: true,
      onClick: (_e, cx) => {
        cx.stop_propagation();
        cx.write_to_clipboard(text);
      },
    });
  }

  // A button in a row that acts and redraws.
  act(id, label, action) {
    return button(label, {
      id,
      onClick: (_e, cx) => {
        cx.stop_propagation();
        action(cx);
        cx.notify();
      },
    });
  }

  // The public IP row: Show until asked, then Asking…, the address with
  // Copy and Hide, or a short error with Try Again.
  publicRow(t) {
    const p = this.pub;
    let value = null;
    let action;
    if (p.state === "asking") value = "Asking…";
    else if (p.state === "shown") {
      value = p.ip;
      action = h_flex()
        .flex_none()
        .items_center()
        .gap(t.component.button.gap)
        .child(this.copyButton("copy-public-ip", p.ip))
        .child(
          this.act("public-ip-hide", "Hide", (_cx) => {
            this.pub = hidePublic(this.pub);
          }),
        );
    } else if (p.state === "failed") {
      value = "Couldn't reach Cloudflare.";
      action = this.act("public-ip-retry", "Try Again", (cx) => this.askPublicIP(cx));
    } else action = this.act("public-ip-show", "Show", (cx) => this.askPublicIP(cx));
    return row("Public IP", value, { action, tall: true }).id("public-ip");
  }

  // One direction's chart: its label and rate, then its bars (newest on
  // the right, matching the rate). In a card, `CHART.height` high; in a
  // tile, it takes the height the window has left (charts take extra
  // height; rows don't), so the bars are shares of it.
  chart(t, key, label, now, color, fill) {
    const c = t.component;
    const high = fill ? 100 : CHART.height;
    const heights = bars(this.history, key, high, slots(interval(settings().refresh)));
    const bar = (h) => (fill ? `${h}%` : h);
    return v_flex()
      .when(fill, (el) => el.flex_1())
      .child(row(label, rate(now)))
      .child(
        h_flex()
          .id(`spark-${key}`)
          .when(fill, (el) => el.flex_1().min_h(CHART.height))
          .when(!fill, (el) => el.h(CHART.height))
          .px(c.row.paddingX)
          .mb(t.space["4"])
          .items_end()
          .gap(CHART.gap)
          .children(heights.map((h) => (h ? div().flex_1().h(bar(h)).bg(color) : div().flex_1().h(CHART.zero).bg(t.border)))),
      );
  }

  // The charts in two columns: one box the left column's height, the two
  // charts halves of it, and the note inside the box at its foot, so the
  // boxes end level (below it, the note would hang past the left column).
  wideCharts(t, down, up, note) {
    const c = t.component;
    return section(
      { grow: true },
      v_flex()
        .id("wifi-chart-box")
        .flex_1()
        .child(down)
        .child(div().h(c.line.width).mx(c.row.paddingX).bg(t.border))
        .child(up)
        .child(typeset(div(), t.type.footnote).id("wifi-note").flex_none().px(c.row.paddingX).text_color(t.muted).child(note)),
    );
  }

  card(p, t) {
    const c = t.component;
    const mode = layout(p.place, p.width, p.height);
    const tile = mode !== "card";
    // In a tile: the window's padding at the sides and bottom (its title
    // bar is above), filling the window. While the tile opens (height 0)
    // it measures what's drawn: one column, a card's width, so the window
    // opens at its content's natural size. In a popover, the popover is
    // the card's box.
    const opening = mode === "opening";
    const frame = (el) =>
      tile
        ? v_flex()
            .id("wifi-tile")
            .when(opening, (f) => f.w(c.card.width))
            .when(!opening, (f) => f.size_full().overflow_y_scroll())
            .px(c.tile.padding)
            .pb(c.tile.padding)
            .child(el.flex_1())
        : el;
    const i = this.info;
    if (!i) {
      if (this.failed)
        return frame(
          state({
            icon: "triangle-alert",
            error: true,
            title: "Couldn't read Wi-Fi",
            hint: "macOS didn't answer. Your connection isn't affected.",
            action: this.act("wifi-retry", "Try Again", (cx) => this.read(cx)),
          }),
        );
      if (!this.loaded) return frame(state({ title: "Reading Wi-Fi…" }));
      return frame(state({ icon: "wifi-off", title: "Wi-Fi is off", hint: "Turn it on in Control Center to see your network here." }));
    }
    const q = quality(i.rssi);
    const width = typeof i.width === "number" ? `${i.width} MHz` : "–";
    const link = section(
      row("Signal", dbm(i.rssi)),
      row("Noise", dbm(i.noise)),
      row("Channel", `${i.channel ?? "–"} · ${band(i.band)} · ${width}`),
      row("Link speed", speed(i.txRate)),
      row("Security", i.security || "–"),
    );
    const addresses = section(
      row("Local IP", i.ip || "None", i.ip ? { action: this.copyButton("copy-ip", i.ip) } : {}),
      this.publicRow(t),
      row("Router", i.router || "None", i.router ? { action: this.copyButton("copy-router", i.router) } : {}),
    );
    // Two equal columns from TWO_COLUMNS wide (a tile only, once it has
    // opened): the details and addresses on the left, the charts on the
    // right. In one column the charts take the height left over.
    const wide = mode === "columns";
    const fill = tile && !opening;
    const seconds = Math.round(WINDOW_MS / 1000);
    const note = `Last ${seconds} seconds`;
    const down = this.chart(t, "down", "Download", this.rates?.down, t.chartA, fill);
    const up = this.chart(t, "up", "Upload", this.rates?.up, t.chartB, fill);
    const charts = wide ? this.wideCharts(t, down, up, note) : section({ note, grow: fill }, down, up);    // Without Location, macOS keeps the network's name: said in place of
    // the subtitle, with a way to allow it (Preferences › Permissions).
    const named = Boolean(this.name);
    const allow = named
      ? null
      : h_flex()
          .px(c.row.paddingX)
          .child(
            button("Allow Location…", {
              id: "allow-location",
              onClick: (_e, cx) => {
                cx.stop_propagation();
                openPreferences();
              },
            }),
          );
    const head = named
      ? { title: this.name, subtitle: q ? `${q} signal` : null }
      : { title: "Connected", subtitle: "macOS shares the network's name only with apps that have Location access." };
    // The left column sets the height. The right one is out of the flow
    // (absolute, inset 0, in a relative column), so it's exactly as tall
    // as the left and never adds to the window's height. In a taller
    // window the columns keep that height, level, at the top: stretching
    // them would leave a gap between the details and the addresses, or
    // empty space in a box.
    const body = wide
      ? h_flex()
          .id("wifi-columns")
          .flex_none()
          .items_stretch()
          .gap(c.section.gap)
          .child(v_flex().id("wifi-left").flex_1().min_w(0).gap(c.section.gap).child(link).child(addresses))
          .child(v_flex().id("wifi-right").flex_1().min_w(0).relative().child(v_flex().id("wifi-charts").absolute().inset_0().child(charts)))
      : null;
    return frame(card({ ...head, bare: true }, allow, ...(wide ? [body] : [link, addresses, charts])));
  }
}
