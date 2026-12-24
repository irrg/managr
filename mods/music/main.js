// Music: what's playing, with play/pause, previous and next. Music is read
// through AppleScript: every second in a popover or tile, every three in the
// rail. Reading checks Music runs first, so it never launches it.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, appleScript, props, activateApp } from "managr";
import { state, typeset } from "managr/ui";
import { parse } from "./track.js";

// One line back: state, then name, artist, position and duration, split by tabs.
// Asking whether it runs first, so reading never launches it.
const READ = `if application "Music" is not running then return "closed"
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
    // Every second where the progress bar shows (popover, tile); the rail's
    // play/pause button only needs to keep up roughly.
    cx.timer.every(props().place === "rail" ? 3000 : 1000, (cx) => this.read(cx));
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

  // Only while Music runs: telling a closed app anything launches it.
  send(command, cx) {
    cx.spawn(async (cx) => {
      await appleScript(`if application "Music" is running then tell application "Music" to ${COMMANDS[command]}`).catch(() => null);
      this.read(cx);
    });
  }

  // A transport control: an icon in a round button, hovered and pressed
  // as a row is. `big` for the middle one.
  button(id, icon, t, big = false) {
    const c = t.component;
    const side = big ? c.button.largeHeight + 2 * t.space["2"] : c.button.largeHeight;
    return div()
      .id(id)
      .size(side)
      .flex_none()
      .rounded(t.radius.full)
      .flex()
      .items_center()
      .justify_center()
      .hover((s) => s.bg(t.hover))
      .active((s) => s.bg(t.selected))
      .on_click((_e, cx) => this.send(id.replace(/^big-/, ""), cx))
      .child(svg(`icons/${icon}.svg`).size(big ? c.icon.largeSize : c.icon.size).text_color(t.fg));
  }

  // In the rail, in place of Music's icon: a play/pause button (play
  // while stopped too: a click starts it), or a note while Music is closed
  // or unread (a click opens Music).
  rail(p, t) {
    const now = this.now;
    const playing = now?.state === "playing";
    const closed = !now || now.state === "closed";
    // In the app icon's shape the rail gives (props().icon), on our own
    // background (theme().tile); the glyph scales with the icon, a setting
    // (`k`: 1 at the standard 32-point icon).
    const icon = p.icon;
    const k = icon.size / 32;
    const button = div()
      .id("rail-toggle")
      .size(icon.size)
      .flex_none()
      .rounded(icon.radius)
      .flex()
      .items_center()
      .justify_center()
      .bg(t.tile)
      .hover((s) => s.bg(t.selected))
      .on_click((_e, cx) => {
        cx.stop_propagation();
        if (closed) {
          activateApp("com.apple.Music");
          this.read(cx);
        } else this.send("toggle", cx);
      })
      .child(svg(`icons/${closed ? "music" : playing ? "pause" : "play"}.svg`).size(Math.round(t.component.icon.size * k)).text_color(t.fg));
    return div().w(p.width).h(p.height).flex().items_center().justify_center().child(button);
  }

  // What's playing: the track, its artist, how far in, and the controls.
  player(t, heading) {
    const c = t.component;
    const now = this.now;
    const stopped = !now || now.state === "stopped" || now.state === "closed";
    const playing = now?.state === "playing";
    const done = !stopped && now.duration > 0 ? Math.min(1, now.position / now.duration) : 0;
    const prefix = heading ? "big-" : "";
    return v_flex()
      .gap(c.section.gap)
      .font_family(t.font)
      .child(
        v_flex()
          .px(c.row.paddingX)
          .min_w(0)
          .child(typeset(div(), heading ? t.type.title : t.type.body).text_color(t.fg).truncate().child(stopped ? "Nothing playing" : now.title))
          .when(!stopped && Boolean(now.artist), (el) => el.child(typeset(div(), t.type.footnote).text_color(t.muted).truncate().child(now.artist))),
      )
      .when(!stopped, (el) =>
        el.child(
          div()
            .mx(c.row.paddingX)
            .h(t.space["1"])
            .rounded(t.radius.full)
            .bg(t.border)
            .child(div().h(t.space["1"]).rounded(t.radius.full).bg(t.muted).w(`${(done * 100).toFixed(1)}%`)),
        ),
      )
      .child(
        h_flex()
          .justify_center()
          .items_center()
          .gap(c.row.gap)
          .child(this.button(`${prefix}previous`, "skip-back", t))
          .child(this.button(`${prefix}toggle`, playing ? "pause" : "play", t, true))
          .child(this.button(`${prefix}next`, "skip-forward", t)),
      );
  }

  render() {
    const t = theme();
    const c = t.component;
    const p = props();
    if (p.place === "rail") return this.rail(p, t);
    const tile = p.place === "tile";
    const frame = (el) => (tile ? v_flex().px(c.tile.padding).pb(c.tile.padding).child(el) : el);
    if (this.error) return frame(state({ icon: "music", error: true, title: "Music can't be read", hint: "Allow Managr to control Music when asked." }));
    if (!this.now) return div().min_h(c.row.tallHeight);
    return frame(this.player(t, tile));
  }
}
