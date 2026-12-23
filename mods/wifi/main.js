// Wi-Fi: a rail item whose bars show signal strength, and a card (also a
// tile) with the link's details and live rates. Everything is read on this
// Mac through the network and location capabilities, except the public IP:
// one request to Cloudflare (publicIP capability) each time the person
// clicks Show, kept in memory until Hide or the network changes.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props, settings, checking, hasIcon, wifiInfo, wifiName, networkRates, publicIP, shared, share } from "managr";
import { interval, due, follow, askName, linkOf, quality, icon, rate, band, speed, dbm, push, bars, slots, WINDOW_MS } from "./wifi.js";
import { PUBLIC_HIDDEN, netOf, askPublic, gotPublic, hidePublic, onNet } from "./wifi.js";

// The rate history lives in memory, shared between this mod's copies (the
// rail item stays loaded; a card opening later picks up its history).
const KEY = "wifi.history";
let copies = 0;

export default class Wifi extends View {
  init(_props, cx) {
    this.info = null;
    this.name = null;
    this.loaded = false;
    this.rates = null;
    this.history = [];
    this.last = 0;
    this.copied = null;
    // The public IP: this copy's only, never shared or stored.
    this.pub = PUBLIC_HIDDEN;
    this.me = ++copies;
    this.asked = null;
    if (checking()) return;
    this.read(cx);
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
      } catch (_e) {
        this.info = null;
        this.name = null;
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

  // One rates sample, unless another copy of this mod is the one sampling
  // (follow()): then use its history rather than splitting the counters'
  // interval. The rail item stays loaded and keeps the history, so a card
  // opens with the last minute already drawn; that costs a read every
  // refresh while the item is in the rail.
  sample() {
    const now = Date.now();
    const theirs = shared(KEY);
    const ours = follow(theirs, this.me, now, interval(settings().refresh));
    if (ours) {
      this.history = theirs.history;
      this.rates = theirs.rates;
      return;
    }
    let r = null;
    try {
      r = networkRates();
    } catch (_e) {
      r = null;
    }
    // Whichever history reaches back further: a card opening late starts
    // from the rail item's.
    const valid = Array.isArray(theirs?.history) && typeof theirs.at === "number" && theirs.at <= now;
    const base = valid && theirs.history.length >= this.history.length ? theirs.history : this.history;
    this.history = push(base, { at: now, up: r?.up ?? null, down: r?.down ?? null }, now);
    this.rates = r;
    share(KEY, { at: now, by: this.me, history: this.history, rates: r });
  }

  copy(cx, id, text) {
    cx.write_to_clipboard(text);
    this.copied = id;
    // The latest click's timer clears it.
    const n = (this.copies = (this.copies ?? 0) + 1);
    cx.timer.after(1500, (cx) => {
      if (n !== this.copies) return;
      this.copied = null;
      cx.notify();
    });
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    return this.card(p, t);
  }

  rail(p, t) {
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
      .child(svg(`icons/${glyph}.svg`).size(Math.round(16 * k)).text_color(this.info ? t.fg : t.dim));
  }

  row(t, label, value, extra) {
    return h_flex()
      .justify_between()
      .gap(12)
      .child(div().text_size(12).text_color(t.muted).child(label))
      .child(
        h_flex()
          .gap(6)
          .items_center()
          .min_w(0)
          .child(div().text_size(12).text_color(t.fg).truncate().child(value))
          .when(Boolean(extra), (el) => el.child(extra)),
      );
  }

  // A small bordered button, as Copy is.
  button(t, id, label, action) {
    return div()
      .id(id)
      .flex_none()
      .px(6)
      .rounded(4)
      .border(1)
      .border_color(t.border)
      .text_size(11)
      .text_color(t.muted)
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        action(cx);
        cx.notify();
      })
      .child(label);
  }

  copyButton(t, id, text) {
    return this.button(t, id, this.copied === id ? "Copied" : "Copy", (cx) => this.copy(cx, id, text));
  }

  // The public IP row: Show until asked, then Asking…, the address with
  // Copy and Hide, or a short error with Try Again.
  publicRow(t) {
    const p = this.pub;
    const value = (text, color) => div().text_size(12).text_color(color).truncate().child(text);
    let right;
    if (p.state === "asking") right = [value("Asking…", t.dim)];
    else if (p.state === "shown")
      right = [
        value(p.ip, t.fg),
        this.copyButton(t, "copy-public-ip", p.ip),
        this.button(t, "public-ip-hide", "Hide", (_cx) => {
          this.pub = hidePublic(this.pub);
        }),
      ];
    else if (p.state === "failed")
      right = [value("Couldn't reach Cloudflare.", t.muted), this.button(t, "public-ip-retry", "Try Again", (cx) => this.askPublicIP(cx))];
    else right = [this.button(t, "public-ip-show", "Show", (cx) => this.askPublicIP(cx))];
    return h_flex()
      .id("public-ip")
      .justify_between()
      .gap(12)
      .child(div().text_size(12).text_color(t.muted).child("Public IP"))
      .child(h_flex().gap(6).items_center().min_w(0).children(right));
  }

  spark(t, key, label, now) {
    const heights = bars(this.history, key, 20, slots(interval(settings().refresh)));
    return v_flex()
      .gap(2)
      .child(this.row(t, label, rate(now)))
      .child(
        h_flex()
          .id(`spark-${key}`)
          .h(20)
          .items_end()
          .gap(1)
          .children(heights.map((h) => div().flex_1().h(Math.max(1, h ?? 0)).rounded(1).bg(h ? t.muted : t.border))),
      );
  }

  card(p, t) {
    const tile = p.place === "tile";
    const box = v_flex().gap(8).when(tile, (el) => el.p(24)).when(!tile, (el) => el.px(12).py(10));
    const i = this.info;
    if (!i) {
      const msg = this.loaded ? "Wi-Fi is off or not joined to a network." : "Reading Wi-Fi…";
      return box.child(div().text_size(12).text_color(t.dim).child(msg));
    }
    const q = quality(i.rssi);
    const title = this.name
      ? div().text_size(13).font_weight(600).text_color(t.fg).truncate().child(this.name)
      : div().text_size(12).text_color(t.dim).child("Allow Location for Managr in System Settings › Privacy & Security to see the network's name.");
    const width = typeof i.width === "number" ? `${i.width} MHz` : "–";
    return box
      .child(title)
      .child(
        v_flex()
          .gap(3)
          .child(this.row(t, "Signal", `${dbm(i.rssi)}${q ? ` · ${q}` : ""}`))
          .child(this.row(t, "Noise", dbm(i.noise)))
          .child(this.row(t, "Channel", `${i.channel ?? "–"} · ${band(i.band)} · ${width}`))
          .child(this.row(t, "Link speed", speed(i.txRate)))
          .child(this.row(t, "Security", i.security || "–")),
      )
      .child(div().h(1).bg(t.border))
      .child(
        v_flex()
          .gap(3)
          .child(this.row(t, "Local IP", i.ip || "None", i.ip ? this.copyButton(t, "copy-ip", i.ip) : null))
          .child(this.publicRow(t))
          .child(this.row(t, "Router", i.router || "None")),
      )
      .child(div().h(1).bg(t.border))
      .child(this.spark(t, "down", "Download", this.rates?.down))
      .child(this.spark(t, "up", "Upload", this.rates?.up))
      .child(div().text_size(10).text_color(t.dim).child(`Last ${Math.round(WINDOW_MS / 1000)} seconds`));
  }
}
