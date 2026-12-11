// Music: what's playing, with play/pause, previous and next. A Sidestep
// widget, written like a herdr mod: Music is read through AppleScript every
// second while the popover is open.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, appleScript, props } from "sidestep";
import { parse } from "./track.js";

// One line back: state, then name, artist, position and duration, split by tabs.
// Asking whether it runs first, so reading never launches it.
const READ = `if application "Music" is not running then return "stopped"
tell application "Music"
  set s to player state as text
  if s is "stopped" then return s
  set t to current track
  return s & tab & (name of t) & tab & (artist of t) & tab & (player position as text) & tab & (duration of t as text)
end tell`;

const COMMANDS = { toggle: "playpause", previous: "previous track", next: "next track" };

export default class Music extends View {
  init(_props, cx) {
    this.now = null;
    this.error = null;
    this.read(cx);
    cx.timer.every(1000, (cx) => this.read(cx));
  }

  read(cx) {
    cx.spawn(async (cx) => {
      try {
        this.now = parse(await appleScript(READ));
        this.error = null;
      } catch (e) {
        this.error = String(e.message ?? e);
      }
      cx.notify();
    });
  }

  send(command, cx) {
    cx.spawn(async (cx) => {
      await appleScript(`tell application "Music" to ${COMMANDS[command]}`).catch(() => null);
      this.read(cx);
    });
  }

  button(id, icon, t, size = 16) {
    return div()
      .id(id)
      .size(30)
      .rounded(15)
      .flex()
      .items_center()
      .justify_center()
      .hover((s) => s.bg(t.border))
      .on_click((_e, cx) => this.send(id, cx))
      .child(svg(`icons/${icon}.svg`).size(size).text_color(t.fg));
  }

  // In the rail, in place of Music's icon: a play/pause button (narrow), and
  // the song beside it (wide). One short line each, read left to right.
  rail(p, t) {
    const now = this.now;
    const playing = now?.state === "playing";
    const stopped = !now || now.state === "stopped";
    const button = div()
      .id("rail-toggle")
      .size(32)
      .flex_none()
      .rounded(16)
      .flex()
      .items_center()
      .justify_center()
      .bg(t.border)
      .hover((s) => s.opacity(0.8))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        this.send("toggle", cx);
      })
      .child(svg(`icons/${stopped ? "music" : playing ? "pause" : "play"}.svg`).size(15).text_color(t.fg));
    if (p.size !== "tile") return div().w(p.width).h(p.height).flex().items_center().justify_center().child(button);
    return h_flex()
      .w(p.width)
      .h(p.height)
      .px(4)
      .gap(6)
      .items_center()
      .child(button)
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().text_size(11).text_color(t.fg).truncate().child(stopped ? "Music" : now.title))
          .when(!stopped && Boolean(now.artist), (el) => el.child(div().text_size(10).text_color(t.muted).truncate().child(now.artist))),
      );
  }

  // As a tile among windows: the player, large and centered in its space.
  big(p, t) {
    const now = this.now;
    const stopped = !now || now.state === "stopped";
    const playing = now?.state === "playing";
    const done = !stopped && now.duration > 0 ? Math.min(1, now.position / now.duration) : 0;
    const width = Math.max(160, p.width - 48);
    const button = (id, icon, size) =>
      div()
        .id(`big-${id}`)
        .size(size + 24)
        .rounded((size + 24) / 2)
        .flex()
        .items_center()
        .justify_center()
        .hover((s) => s.bg(t.border))
        .on_click((_e, cx) => this.send(id, cx))
        .child(svg(`icons/${icon}.svg`).size(size).text_color(t.fg));
    // Its natural size, padded: the tile's window fits itself to this.
    return v_flex()
      .p(24)
      .child(
        v_flex()
          .w(width)
          .gap(14)
          .child(div().text_size(26).font_weight(600).text_color(t.fg).truncate().child(stopped ? "Nothing playing" : now.title))
          .when(!stopped && Boolean(now.artist), (el) => el.child(div().text_size(16).text_color(t.muted).truncate().child(now.artist)))
          .when(!stopped, (el) =>
            el.child(div().h(4).w_full().rounded(2).bg(t.border).child(div().h(4).rounded(2).bg(t.muted).w(`${(done * 100).toFixed(1)}%`))),
          )
          .child(
            h_flex()
              .justify_center()
              .gap(16)
              .child(button("previous", "skip-back", 22))
              .child(button("toggle", playing ? "pause" : "play", 30))
              .child(button("next", "skip-forward", 22)),
          ),
      );
  }

  render() {
    const t = theme();
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    if (p.place === "tile") return this.big(p, t);
    const now = this.now;
    if (this.error) return div().px(12).py(10).text_size(12).text_color(t.dim).child("Music can't be read. Allow Sidestep to control Music when asked.");
    if (!now) return div().h(64);
    const playing = now.state === "playing";
    const done = now.duration > 0 ? Math.min(1, now.position / now.duration) : 0;
    return v_flex()
      .px(12)
      .py(10)
      .gap(8)
      .child(
        v_flex()
          .min_w(0)
          .child(div().text_size(13).text_color(t.fg).truncate().child(now.state === "stopped" ? "Nothing playing" : now.title))
          .when(Boolean(now.artist), (el) => el.child(div().text_size(12).text_color(t.muted).truncate().child(now.artist))),
      )
      .when(now.state !== "stopped", (el) =>
        el.child(div().h(2).w_full().rounded(1).bg(t.border).child(div().h(2).rounded(1).bg(t.muted).w(`${(done * 100).toFixed(1)}%`))),
      )
      .child(
        h_flex()
          .justify_center()
          .gap(8)
          .child(this.button("previous", "skip-back", t))
          .child(this.button("toggle", playing ? "pause" : "play", t, 18))
          .child(this.button("next", "skip-forward", t)),
      );
  }
}
