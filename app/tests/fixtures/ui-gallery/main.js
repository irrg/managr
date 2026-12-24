// Every managr/ui component in every state it can be drawn in at rest
// (hover, pressed and focus need a pointer or the keyboard): for the tests
// (test/ui.test.js, app/tests/check.rs) and for looking at
// (`managr check --wait 500 --shot gallery.png --size 1200x1500`).
// Laid out like docs/design/2026-12-23/components-light.png.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex, InputState } from "gpui-base";
import { theme } from "managr";
import { card, section, row, button, iconButton, toggle, badge, iconTile, field, state, permission, choice } from "managr/ui";

export default class Gallery extends View {
  init(_props, cx) {
    this.on = true;
    this.seconds = false;
    this.edge = "left";
    this.dock = "keep";
    this.rest = InputState.new({ placeholder: "Placeholder" });
    this.focused = InputState.new({ value: "Build timer" });
    this.wrong = InputState.new({ value: "build/timer" });
    this.off = InputState.new({ value: "Can't change this" });
  }

  render(cx) {
    const t = theme();
    const c = t.component;
    const note = () => {};
    const head = (title, hint) =>
      v_flex()
        .px(c.row.paddingX)
        .child(div().text_size(t.type.headline.size).font_weight(t.type.headline.weight).text_color(t.fg).child(title))
        .child(div().text_size(t.type.footnote.size).text_color(t.muted).child(hint));
    // A card's box at the column's width: the design's sheet is wider
    // than a popover's card.
    const panel = (...kids) =>
      v_flex().w_full().px(c.card.paddingX).py(c.card.paddingY).gap(c.section.gap).rounded(c.card.radius).bg(t.surface).border(c.line.width).border_color(t.border).children(kids);
    const block = (title, hint, ...kids) => v_flex().gap(c.section.headingGap).child(head(title, hint)).children(kids);
    const line = (label, ...kids) =>
      h_flex()
        .gap(c.row.gap)
        .items_center()
        // literal: the gallery's column of labels
        .child(div().w(72).text_size(t.type.footnote.size).text_color(t.muted).child(label))
        .children(kids);

    const buttons = block(
      "Button",
      "24 high, 30 large and capsule. One primary per view.",
      panel(
        line("Rest", button("Continue", { id: "b-primary", kind: "primary", onClick: note }), button("Allow", { id: "b-quiet", onClick: note }), button("Remove", { id: "b-destructive", kind: "destructive", confirm: "Remove Mod", onClick: note }), button("Log", { id: "b-link", kind: "link", icon: "arrow-up-right", onClick: note })),
        line("Disabled", button("Continue", { id: "b-primary-off", kind: "primary", disabled: true }), button("Allow", { id: "b-quiet-off", disabled: true }), button("Remove", { id: "b-destructive-off", kind: "destructive", disabled: true }), button("Log", { id: "b-link-off", kind: "link", icon: "arrow-up-right", disabled: true })),
        line("Large", button("Continue", { id: "b-large", kind: "primary", large: true, onClick: note }), button("Not Now", { id: "b-large-quiet", large: true, onClick: note })),
        line("Icon", button("Choose", { id: "b-choose", icon: "chevrons-up-down", onClick: note }), iconButton("copy", { id: "ib-copy", label: "Copy", onClick: note }), iconButton("copy", { id: "ib-off", label: "Copy", disabled: true })),
      ),
    );

    const cards = block(
      "Card and section",
      "12 padding, 12 between groups. Rows sit in a group.",
      card(
        { title: "Card title", subtitle: "Subtitle in muted" },
        section({ heading: "Section heading", note: "Section note" }, row("Label", "Value"), row("Label", "Value")),
      ),
    );

    const empty = block(
      "Empty and error",
      "Say what's true, then the one thing to do.",
      panel(
        state({ icon: "inbox", title: "Nothing wants you", hint: "Signals from your apps show up here." }),
        state({ icon: "triangle-alert", title: "Couldn't load events", hint: "Calendar access is off.", error: true, action: button("Open Settings", { id: "s-settings", onClick: note }) }),
      ),
    );

    const rows = block(
      "Row",
      "28 high; 36 with a control, 48 with a second line.",
      panel(
        section(
          row("Link speed", "432 Mbps"),
          row("Theme files", null, { action: button("Show in Finder", { id: "r-finder", onClick: note }) }),
          row("Hide the Dock", null, { action: toggle(this.on, { id: "r-dock", onChange: (on, cx) => ((this.on = on), cx.notify()) }) }),
          row("Show seconds", null, { subtitle: "With a second line", action: toggle(this.seconds, { id: "r-seconds", onChange: (on, cx) => ((this.seconds = on), cx.notify()) }) }),
          row("Not available", null, { disabled: true, action: toggle(false, { id: "r-off", disabled: true }) }),
          row("Local IP", "192.168.4.34", { action: iconButton("copy", { id: "r-copy", label: "Copy", onClick: note }) }),
          row("Error", null, { subtitle: "Something went wrong", danger: true }),
          row("Muted", "Value", { muted: true }),
        ),
      ),
    );

    const badges = block(
      "Badge",
      "Count 16, dot 8. Red only for what wants you.",
      panel(
        line("Wants you", badge(3), badge(27), badge(120), badge(true), badge(0)),
        line("Quiet", badge(3, { kind: "quiet" }), badge(27, { kind: "quiet" }), badge(120, { kind: "quiet" }), badge(true, { kind: "quiet" })),
      ),
    );

    const fields = block(
      "Text field",
      "28 high, label above, message below.",
      panel(
        field(this.rest, { label: "Rest", message: "Letters, digits and dashes." }),
        field(this.focused, { label: "Focused (click it)" }),
        field(this.wrong, { label: "Error", error: "A name can't contain a slash." }),
        field(this.off, { label: "Disabled", disabled: true }),
      ),
    );

    const list = block(
      "Row in a list",
      "The same row, with an icon. 28 high, or 48.",
      panel(
        v_flex().children([
          row("At rest", null, { icon: "folder", id: "l-rest", onClick: note }),
          row("Disabled", null, { icon: "folder", id: "l-disabled", disabled: true, onClick: note }),
          row("Current", null, { icon: "folder", id: "l-current", current: true, onClick: note, action: badge(2) }),
          row("With an icon tile", null, { icon: iconTile("folder", "blue") }),
          row("Two lines", null, { icon: iconTile("message-circle", "green"), subtitle: "Subtitle in muted", id: "l-two", onClick: note, action: svg("icons/chevron-right.svg").size(c.icon.smallSize).text_color(t.muted) }),
        ]),
      ),
    );

    const permissions = block(
      "Permission row",
      "48 high. The reason is always shown.",
      panel(
        section(
          permission("Window access", { icon: "app-window", color: "blue", why: "Brings windows forward", state: "needed", primary: false, onAllow: note }),
          permission("Calendars", { icon: "calendar", color: "orange", why: "Shows your next event", state: "allowed" }),
          permission("Screen Recording", { icon: "monitor", color: "purple", why: "Window previews", state: "later" }),
          permission("Location", { icon: "map-pin", color: "blue", why: "Wi-Fi name", state: "denied", onSettings: note }),
        ),
      ),
    );

    const tiles = block(
      "Icon tile and choice",
      "Six fills; pick one of two or three pictures.",
      panel(
        h_flex().gap(c.row.gap).children(["blue", "green", "orange", "purple", "teal", "gray"].map((k) => iconTile("star", k))),
        h_flex()
          .gap(c.row.gap)
          .child(choice((mark) => div().absolute().left(t.space["2"]).top(t.space["2"]).bottom(t.space["2"]).w(t.space["3"]).rounded(t.radius.xs).bg(mark), { id: "c-left", label: "Left", chosen: this.edge === "left", onClick: (e, cx) => ((this.edge = "left"), cx.notify()) }))
          .child(choice((mark) => div().absolute().right(t.space["2"]).top(t.space["2"]).bottom(t.space["2"]).w(t.space["3"]).rounded(t.radius.xs).bg(mark), { id: "c-right", label: "Right", chosen: this.edge === "right", onClick: (e, cx) => ((this.edge = "right"), cx.notify()) })),
        h_flex()
          .gap(c.row.gap)
          .child(choice(div(), { id: "c-keep", label: "Keep", subtitle: "The Dock stays as it is.", chosen: this.dock === "keep", onClick: (e, cx) => ((this.dock = "keep"), cx.notify()) }))
          .child(choice(div(), { id: "c-hide", label: "Hide", subtitle: "Managr hides it, and puts it back.", chosen: this.dock === "hide", onClick: (e, cx) => ((this.dock = "hide"), cx.notify()) })),
      ),
    );

    // literal: as wide as the design's setup card (components.md §6)
    const column = (...kids) => v_flex().w(348).flex_none().gap(t.space["12"]).children(kids);
    return h_flex()
      .size_full()
      .items_start()
      .gap(t.space["12"])
      .p(t.space["12"])
      .bg(t.rail)
      .font_family(t.font)
      .child(column(buttons, cards, empty))
      .child(column(rows, badges, fields))
      .child(column(list, permissions, tiles));
  }
}
