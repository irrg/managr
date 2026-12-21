// Wi-Fi: the Menu Bar band's Wi-Fi item, through its routes. As the
// item's icon (props().place "menubar") it draws bars from the signal and,
// in the wide rail, a tiny up/down rate beside them; as its card
// ("popover") the network's name, signal, noise, channel, link speed,
// addresses, and live traffic with a short sparkline. The Menu Bar mod
// adds "Open Wi-Fi menu…" under the card. It reads only while it's drawn:
// each second with the card open, every two seconds as an icon.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { theme, props, wifiInfo, networkRates } from "managr";
import { quality, barsIcon, rateText, details, pushed, spark, pollStep, title } from "./wifi.js";

// The sparkline's height and bar width, in points.
const SPARK_H = 18;
const BAR_W = 3;
// Room for the wide icon's rates beside its bars (the Menu Bar mod gives
// a routed icon this much more in the wide rail).
const RATES_W = 44;

export default class Wifi extends View {
  init(_props, cx) {
    this.card = props().place !== "menubar";
    this.info = undefined; // undefined until read; null when not joined
    this.rates = null;
    this.ups = [];
    this.downs = [];
    this.busy = false;
    this.seen = "";
    this.drawn = 0; // when it last drew
    this.asked = 0; // when it last asked to redraw
    this.read(cx);
    cx.timer.every(this.card ? 1000 : 2000, (cx) => this.tick(cx));
  }

  // Each tick: read only while drawn (pollStep), never while drawing.
  tick(cx) {
    const step = pollStep(this.drawn, this.asked, Date.now());
    if (step === "skip") return;
    if (step === "probe") return this.redraw(cx);
    this.read(cx);
  }

  redraw(cx) {
    this.asked = Date.now();
    cx.notify();
  }

  // Rates are wanted by the card and the wide icon.
  wantsRates() {
    return this.card || Boolean(props().wide);
  }

  read(cx) {
    if (this.busy) return;
    this.busy = true;
    cx.spawn(async (cx) => {
      try {
        let info = null;
        // Each read's own error: one that worked clears the last.
        let error = null;
        try {
          info = await wifiInfo();
        } catch (e) {
          error = String(e?.message ?? e);
        }
        this.info = info ?? null;
        this.error = error;
        if (this.wantsRates()) {
          try {
            this.rates = networkRates();
          } catch {
            this.rates = null;
          }
          if (this.card) {
            this.ups = pushed(this.ups, this.rates?.up);
            this.downs = pushed(this.downs, this.rates?.down);
          }
        }
        const now = JSON.stringify([this.info, this.rates, this.error ?? null]);
        if (now !== this.seen) {
          this.seen = now;
          this.redraw(cx);
        }
      } finally {
        this.busy = false;
      }
    });
  }

  render() {
    // Only a note of when: what it draws comes from the last read.
    this.drawn = Date.now();
    const t = theme();
    const p = props();
    return this.card ? this.renderCard(t, p) : this.renderIcon(t, p);
  }

  // The item's face in the band: bars, and wide, the rates beside them.
  renderIcon(t, p) {
    const size = p.size ?? 16;
    const weak = (quality(this.info?.rssi)?.bars ?? 0) <= 1;
    const bars = svg(`icons/${barsIcon(this.info)}.svg`).size(size).flex_none().text_color(this.info && !weak ? t.fg : t.muted);
    if (!p.wide) return div().id("wifi-icon").size_full().flex().items_center().justify_center().child(bars);
    const rate = (arrow, v) => div().text_size(9).line_height(10).text_color(t.muted).child(`${arrow}${rateText(v, true)}`);
    return h_flex()
      .id("wifi-icon")
      .size_full()
      .items_center()
      .gap(4)
      .pl(Math.max(0, Math.round(((p.height ?? size) - size) / 2)))
      .child(bars)
      .when(Boolean(this.info), (el) => el.child(v_flex().w(RATES_W - 8).child(rate("↑", this.rates?.up)).child(rate("↓", this.rates?.down))));
  }

  // One line of the card: a label, then its value.
  line(label, value, t) {
    return h_flex()
      .id(`wifi-${label}`)
      .h(20)
      .px(12)
      .gap(8)
      .items_center()
      .text_size(12)
      .child(div().w(76).flex_none().text_color(t.muted).child(label))
      .child(div().flex_1().min_w(0).truncate().text_color(t.fg).child(value));
  }

  // Recent readings as bars, oldest first, all on one scale.
  sparkline(list, scale, color, t) {
    return h_flex()
      .h(SPARK_H)
      .items_end()
      .gap(1)
      .children(spark(list, SPARK_H, scale).map((h, i) => div().id(`bar-${i}`).w(BAR_W).h(Math.max(h, 1)).rounded(1).bg(h > 0 ? color : t.border)));
  }

  traffic(t) {
    // Up and down on one scale, so their bars compare.
    const scale = Math.max(1, ...this.ups.filter((v) => v != null), ...this.downs.filter((v) => v != null));
    const row = (id, icon, v, list, color) =>
      h_flex()
        .id(id)
        .px(12)
        .gap(8)
        .items_center()
        .child(svg(`icons/${icon}.svg`).size(12).flex_none().text_color(t.muted))
        .child(div().w(64).flex_none().text_size(12).text_color(t.fg).child(rateText(v)))
        .child(this.sparkline(list, scale, color, t));
    return v_flex()
      .gap(4)
      .child(row("wifi-down", "arrow-down", this.rates?.down, this.downs, t.fg))
      .child(row("wifi-up", "arrow-up", this.rates?.up, this.ups, t.muted));
  }

  renderCard(t) {
    const head = h_flex()
      .id("wifi-title")
      .h(28)
      .px(12)
      .gap(8)
      .items_center()
      .child(svg(`icons/${barsIcon(this.info)}.svg`).size(16).flex_none().text_color(t.fg))
      .child(div().flex_1().min_w(0).truncate().text_size(13).text_color(t.fg).child(title(this.info)));
    const note = (text) => div().px(12).py(4).text_size(12).text_color(t.dim).child(text);
    if (this.info === undefined) return v_flex().py(4).child(head).child(note("Reading…"));
    if (this.info === null) {
      return v_flex()
        .py(4)
        .child(head)
        .child(note(this.error ?? "Wi-Fi is off or not joined to a network."));
    }
    return v_flex()
      .py(4)
      .gap(2)
      .child(head)
      .when(!this.info.ssid, (el) => el.child(note("No network name: macOS shares it only with Location allowed for Managr, and only with the built-in Wi-Fi mod.")))
      .children(details(this.info).map(([label, value]) => this.line(label, value, t)))
      .child(div().h(1).mx(12).my(4).bg(t.border))
      .child(this.traffic(t));
  }
}
