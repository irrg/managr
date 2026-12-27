// managr/ui (app/ui/ui.js), component by component and state by state,
// against docs/design/2026-12-23/components.md §3: which theme token each
// part takes. The fake host's theme() is Managr's own, resolved
// (test/fixtures/theme.json), so every value checked is a real token.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

const GALLERY = "app/tests/fixtures/ui-gallery";
// Mounted once so "managr" (theme()) answers; the components are then
// called directly.
const m = await mount(GALLERY);
const ui = await import("managr/ui");
const { card, section, row, button, iconButton, toggle, badge, iconTile, field, state, permission, choice, typeset } = ui;
const t = defaultTheme();
const c = t.component;
const lh = (size) => `${Math.round(size * 1.25)}px`;
const kids = (el) => el.kids.filter((k) => typeof k === "object");
const texts = (el) => el.findAll((e) => e.kids.some((k) => typeof k === "string"));
const noop = () => {};

test("the gallery draws every component and passes through the harness", () => {
  const tree = m.render();
  for (const id of ["b-primary", "b-destructive", "ib-copy", "r-dock", "c-left", "permission-window-access-allow", "permission-location-settings"]) {
    assert.ok(tree.find(id), id);
  }
  assert.ok(tree.find(/^Nothing wants you$/));
});

test("card: box, title and subtitle", () => {
  const el = card({ title: "Home", subtitle: "Connected" }, "x");
  assert.equal(el.style("bg"), t.surface);
  assert.equal(el.style("border"), c.line.width);
  assert.equal(el.style("border_color"), t.border);
  assert.equal(el.style("w"), c.card.width);
  assert.equal(el.style("rounded"), c.card.radius);
  assert.equal(el.style("px"), c.card.paddingX);
  assert.equal(el.style("py"), c.card.paddingY);
  assert.equal(el.style("gap"), c.section.gap);
  assert.equal(el.style("font_family"), t.font);
  const head = kids(el)[0];
  assert.equal(head.style("px"), c.row.paddingX);
  assert.equal(head.style("pt"), t.space["2"]);
  const [title, sub] = kids(head);
  assert.equal(title.style("text_size"), t.type.headline.size);
  assert.equal(title.style("font_weight"), t.type.headline.weight);
  assert.equal(title.style("line_height"), lh(t.type.headline.size));
  assert.equal(title.style("text_color"), t.fg);
  assert.equal(sub.style("text_size"), t.type.footnote.size);
  assert.equal(sub.style("text_color"), t.muted);
  assert.equal(sub.style("mt"), t.space["1"]);
  // card(...children) works too.
  assert.equal(card("a", "b").kids.length, 2);
  assert.equal(card("a", null, false, undefined).kids.length, 1, "nothing for null, false, undefined");
  // A null subtitle is none: no empty line under the title.
  assert.equal(kids(kids(card({ title: "Trash", subtitle: null }, "x"))[0]).length, 1);
});

test("card: bare, the title and children without the box", () => {
  const el = card({ title: "Home", subtitle: "Connected", bare: true }, "x", null);
  assert.equal(el.style("bg"), undefined);
  assert.equal(el.style("border"), undefined);
  assert.equal(el.style("w"), undefined);
  assert.equal(el.style("px"), undefined);
  assert.equal(el.style("gap"), c.section.gap);
  assert.equal(el.style("font_family"), t.font);
  const [head] = kids(el);
  assert.equal(head.style("px"), c.row.paddingX);
  assert.equal(kids(head)[0].style("text_size"), t.type.headline.size);
  assert.equal(el.kids.length, 2, "the title, then x; null left out");
});

test("typeset: a type style with its line height", async () => {
  const { div } = await import("gpui-kit");
  const el = typeset(div(), t.type.footnote);
  assert.equal(el.style("text_size"), t.type.footnote.size);
  assert.equal(el.style("font_weight"), t.type.footnote.weight);
  assert.equal(el.style("line_height"), lh(t.type.footnote.size));
});

test("section: group, lines between rows only, heading and note", () => {
  const el = section({ heading: "Network", note: "A note" }, row("A", 1), row("B", 2), row("C", 3));
  const [heading, group, note] = kids(el);
  assert.equal(heading.style("text_size"), t.type.headline.size);
  assert.equal(heading.style("pb"), c.section.headingGap);
  assert.equal(heading.style("px"), c.row.paddingX);
  assert.equal(group.style("bg"), t.raised);
  assert.equal(group.style("rounded"), c.section.radius);
  assert.equal(group.style("py"), c.section.paddingY);
  assert.equal(note.style("text_color"), t.muted);
  assert.equal(note.style("pt"), c.section.headingGap);
  const lines = group.kids.filter((k) => k.style("h") === c.line.width);
  assert.equal(lines.length, 2, "two lines between three rows");
  assert.notEqual(group.kids[0].style("h"), c.line.width, "never first");
  assert.notEqual(group.kids.at(-1).style("h"), c.line.width, "never last");
  for (const l of lines) {
    assert.equal(l.style("bg"), t.border);
    assert.equal(l.style("ml"), c.row.paddingX);
    assert.equal(l.style("mr"), c.row.paddingX);
  }
  // Rows with icons: the line starts past the icon.
  const iconned = section(row("A", null, { icon: "wifi" }), row("B", null, { icon: iconTile("wifi") }), row("C"));
  const [l1, l2] = kids(kids(iconned)[0]).filter((k) => k.style("h") === c.line.width);
  assert.equal(l1.style("ml"), c.row.paddingX + c.icon.size + c.row.gap);
  assert.equal(l2.style("ml"), c.row.paddingX + c.icon.tileSize + c.row.gap);
});

test("row: at rest, its parts", () => {
  const el = row("Link speed", "432 Mbps", { icon: "wifi" });
  assert.equal(el.style("min_h"), c.row.height);
  assert.equal(el.style("h"), undefined, "heights are minimums");
  assert.equal(el.style("px"), c.row.paddingX);
  assert.equal(el.style("gap"), c.row.gap);
  assert.equal(el.style("rounded"), c.row.radius);
  assert.equal(el.style("text_size"), t.type.body.size);
  assert.equal(el.style("line_height"), lh(t.type.body.size));
  assert.equal(el.style("text_color"), t.fg);
  assert.equal(el.style("bg"), undefined);
  assert.equal(el.states.hover, undefined, "not clickable: no hover");
  assert.equal(el.states.active, undefined);
  const icon = el.findAll((e) => e.kind === "svg")[0];
  assert.equal(icon.style("size"), c.icon.size);
  assert.equal(icon.style("text_color"), t.fg);
  const value = el.find(/^432 Mbps$/);
  assert.equal(value.style("text_color"), t.muted);
  assert.ok("truncate" in value.styles);
});

test("row: labels never truncate while there's a value; the value truncates first", () => {
  const el = row("Channel", "149 · 5 GHz · 80 MHz", { action: iconButton("copy", { id: "cp", label: "Copy", onClick: noop }) });
  const label = el.find(/^Channel$/);
  const column = kids(el)[0];
  assert.ok("flex_none" in column.styles, "the label keeps its width");
  assert.equal("flex_1" in column.styles, false);
  assert.equal("truncate" in label.styles, false, "the label never truncates");
  assert.ok("whitespace_nowrap" in label.styles, "nor wraps");
  const value = el.find(/^149 · 5 GHz · 80 MHz$/);
  assert.ok("flex_1" in value.styles, "the value takes what's left");
  assert.equal(value.style("min_w"), 0, "and may shrink to nothing");
  assert.ok("truncate" in value.styles);
  assert.ok("text_right" in value.styles);
  // Alone, the label takes the row, and truncates only when nothing else can.
  const alone = row("A long label", null, { action: badge(2) });
  const lone = kids(alone)[0];
  assert.ok("flex_1" in lone.styles);
  assert.equal(lone.style("min_w"), 0);
  assert.ok("truncate" in alone.find(/^A long label$/).styles);
  // An empty value counts as none.
  assert.ok("flex_1" in kids(row("A", ""))[0].styles);
});

test("row: heights with a subtitle, a button, a toggle, or tall", () => {
  assert.equal(row("A", null, { subtitle: "b" }).style("min_h"), c.row.tallHeight);
  assert.equal(row("A", null, { action: button("Go", { id: "g", onClick: noop }) }).style("min_h"), c.row.actionHeight);
  assert.equal(row("A", null, { action: toggle(true, { id: "t", onChange: noop }) }).style("min_h"), c.row.actionHeight);
  assert.equal(row("A", null, { action: badge(2) }).style("min_h"), c.row.height);
  assert.equal(row("A", null, { tall: true }).style("min_h"), c.row.actionHeight);
  const sub = row("A", null, { subtitle: "b" }).find(/^b$/);
  assert.equal(sub.style("text_size"), t.type.footnote.size);
  assert.equal(sub.style("text_color"), t.muted);
  assert.equal(row("A", null, { subtitle: "b", danger: true }).find(/^b$/).style("text_color"), t.danger);
  assert.equal(row("A", "v", { muted: true }).style("text_color"), t.muted);
});

test("row: hovered, pressed, current and disabled", () => {
  const live = row("A", "v", { id: "a", onClick: noop });
  assert.equal(live.styled("hover").style("bg"), t.hover);
  assert.equal(live.styled("active").style("bg"), t.selected);
  assert.ok(live.handlers.click);
  const current = row("A", "v", { id: "a", onClick: noop, current: true });
  assert.equal(current.style("bg"), t.selected);
  assert.equal(current.states.hover, undefined, "current: no hover");
  assert.equal(current.handlers.click, undefined);
  const off = row("A", "v", { id: "a", onClick: noop, disabled: true, icon: "wifi" });
  assert.equal(off.style("text_color"), t.disabled);
  assert.equal(off.find(/^v$/).style("text_color"), t.disabled);
  assert.equal(off.findAll((e) => e.kind === "svg")[0].style("text_color"), t.disabled);
  assert.equal(off.handlers.click, undefined, "disabled: not clickable");
  assert.equal(off.states.hover, undefined);
  assert.throws(() => row("A", null, { onClick: noop }), /needs an id/);
});

test("row: a toggle in it toggles from anywhere on the row", () => {
  let got;
  const el = row("Hide the Dock", null, { action: toggle(false, { id: "dock", onChange: (on) => (got = on) }) });
  assert.equal(el.idOf, "dock-row");
  el.handlers.click({}, m.cx);
  assert.equal(got, true);
  const off = row("Off", null, { action: toggle(false, { id: "x", disabled: true, onChange: noop }) });
  assert.equal(off.handlers.click, undefined);
});

const face = (el) => el.find(`${el.idOf}-face`);

test("button: each kind at rest, hovered and pressed", () => {
  const kinds = {
    quiet: [t.control, t.controlHover, t.fg],
    primary: [t.accent, t.accentHover, t.onAccent],
    destructive: [t.control, t.controlHover, t.danger],
    link: [undefined, undefined, t.fg],
  };
  for (const [kind, [rest, hover, ink]] of Object.entries(kinds)) {
    const el = button("Go", { id: `b-${kind}`, kind, onClick: noop });
    assert.equal(el.kind, "button", kind);
    const f = face(el);
    assert.equal(f.style("bg"), rest, kind);
    assert.equal(f.styled("hover").style("bg"), hover, kind);
    assert.equal(f.styled("active").style("bg"), hover, kind);
    assert.equal(f.style("text_color"), ink, kind);
    assert.equal(f.style("text_size"), t.type.label.size);
    assert.equal(f.style("font_weight"), t.type.label.weight);
    assert.equal(f.style("min_h"), c.button.height);
    assert.equal(f.style("rounded"), c.button.radius);
    assert.equal(f.style("gap"), c.button.gap);
    assert.equal(f.style("px"), kind === "link" ? 0 : c.button.paddingX, kind);
  }
});

test("button: large, with an icon, and disabled", () => {
  const large = face(button("Continue", { id: "l", kind: "primary", large: true, onClick: noop }));
  assert.equal(large.style("min_h"), c.button.largeHeight);
  assert.equal(large.style("rounded"), c.button.largeRadius);
  const icon = face(button("Choose", { id: "i", icon: "chevrons-up-down", onClick: noop })).findAll((e) => e.kind === "svg")[0];
  assert.equal(icon.path, "icons/chevrons-up-down.svg");
  assert.equal(icon.style("size"), c.icon.smallSize);
  for (const kind of ["quiet", "primary", "destructive", "link"]) {
    const el = button("Go", { id: `d-${kind}`, kind, disabled: true, onClick: noop });
    const f = face(el);
    assert.equal(f.style("bg"), kind === "link" ? undefined : t.control, kind);
    assert.equal(f.style("text_color"), t.disabled, kind);
    assert.equal(f.states.hover, undefined, kind);
    assert.equal(el.style("disabled"), true);
    assert.equal(el.handlers.click, undefined, kind);
  }
});

test("button: destructive acts on the second click, naming the act first", async () => {
  let removed = 0;
  const draw = () => button("Remove", { id: "rm", kind: "destructive", confirm: "Remove Mod", onClick: () => removed++ });
  draw().handlers.click({}, m.cx);
  assert.equal(removed, 0);
  assert.ok(draw().find(/^Remove Mod$/));
  draw().handlers.click({}, m.cx);
  assert.equal(removed, 1);
  assert.ok(draw().find(/^Remove$/));
  // Leaving it gives up.
  draw().handlers.click({}, m.cx);
  draw().handlers.hover(false, m.cx);
  assert.ok(draw().find(/^Remove$/));
});

test("button: guarded works only once its window has been clear for GUARD_MS, and goes off when covered", async () => {
  const { watchGuard, guardArmed, rearmGuard, GUARD_MS } = ui;
  let clear = true;
  m.fake.windowClear = () => clear;
  let done = 0;
  const draw = () => button("Install", { id: "g", guarded: true, onClick: () => done++ });
  const ink = () => draw().find("g-face").style("text_color");
  watchGuard(m.cx);
  // Just clear: drawn off, and a click does nothing (and starts the wait over).
  assert.equal(guardArmed(), false);
  assert.equal(ink(), t.disabled);
  await m.advance(GUARD_MS - 100);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 0, "not yet: 400 ms");
  await m.advance(GUARD_MS - 100);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 0, "clicking on and on never lands armed");
  const before = m.cx.notified;
  await m.advance(GUARD_MS);
  assert.equal(guardArmed(), true);
  assert.ok(m.cx.notified > before, "redrawn as it arms");
  assert.equal(ink(), t.fg);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 1);
  // Covered (or no longer key): off at once, asked at the click itself.
  clear = false;
  draw().handlers.click({}, m.cx);
  assert.equal(done, 1, "covered at the click");
  assert.equal(guardArmed(), false);
  // Clear again: GUARD_MS more, counted afresh; a blink starts it over.
  clear = true;
  await m.advance(GUARD_MS - 100);
  clear = false;
  await m.advance(100);
  clear = true;
  await m.advance(GUARD_MS - 100);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 1, "a blink in between starts it over");
  await m.advance(GUARD_MS * 2);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 2);
  // A control that appears under the pointer (a new page, a confirm row)
  // waits its own GUARD_MS, though the window is armed.
  let other = 0;
  const appear = () => button("Replace", { id: "g2", guarded: true, onClick: () => other++ });
  appear().handlers.click({}, m.cx);
  assert.equal(other, 0, "just drawn");
  await m.advance(GUARD_MS);
  appear().handlers.click({}, m.cx);
  assert.equal(other, 1);
  // rearmGuard(): a page changed: every guarded control waits again.
  rearmGuard();
  draw().handlers.click({}, m.cx);
  assert.equal(done, 2, "after rearmGuard");
  await m.advance(GUARD_MS);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 3);
  // A guarded destructive button: its confirm waits too, and both clicks
  // need the window clear.
  let reset = 0;
  const destroy = () => button("Reset", { id: "rg", kind: "destructive", guarded: true, confirm: "Reset Permissions", onClick: () => reset++ });
  destroy();
  await m.advance(GUARD_MS);
  destroy().handlers.click({}, m.cx);
  assert.ok(destroy().find(/^Reset Permissions$/));
  destroy().handlers.click({}, m.cx);
  assert.equal(reset, 0, "the confirm, just shown, waits");
  await m.advance(GUARD_MS);
  destroy().handlers.click({}, m.cx);
  destroy().handlers.click({}, m.cx);
  assert.equal(reset, 0, "dropped clicks start it over, the confirm gone");
  await m.advance(GUARD_MS);
  destroy().handlers.click({}, m.cx);
  await m.advance(GUARD_MS);
  clear = false;
  destroy().handlers.click({}, m.cx);
  assert.equal(reset, 0, "covered at the second click");
  assert.ok(destroy().find(/^Reset$/), "it gave up its confirm");
  clear = true;
  await m.advance(GUARD_MS * 2);
  destroy().handlers.click({}, m.cx);
  await m.advance(GUARD_MS);
  destroy().handlers.click({}, m.cx);
  assert.equal(reset, 1);
  // A guarded switch.
  let flips = 0;
  const sw = () => toggle(false, { id: "gs", guarded: true, onChange: () => flips++ });
  sw().handlers.click({}, m.cx);
  assert.equal(flips, 0);
  await m.advance(GUARD_MS * 2);
  sw().handlers.click({}, m.cx);
  assert.equal(flips, 1);
  // A throwing windowClear counts as covered.
  m.fake.windowClear = () => {
    throw new Error("no window");
  };
  await m.advance(GUARD_MS * 2);
  assert.equal(guardArmed(), false);
  // Unguarded buttons never wait.
  let plain = 0;
  button("Go", { id: "p", onClick: () => plain++ }).handlers.click({}, m.cx);
  assert.equal(plain, 1);
  m.fake.windowClear = () => true;
});

test("guarded: covered for HINT_MS, it says which app covers it; moving the window starts the wait over", async () => {
  const { watchGuard, guardArmed, guardHint, GUARD_MS, HINT_MS } = ui;
  let clear = true;
  let frame = { x: 10, y: 20, width: 400, height: 300 };
  let cover = "Notes";
  let asked = 0;
  m.fake.windowClear = () => clear;
  m.fake.windowFrame = () => frame;
  m.fake.windowCoveredBy = () => (asked++, cover);
  let done = 0;
  const draw = () => button("Install", { id: "h", guarded: true, onClick: () => done++ });
  const sw = () => toggle(false, { id: "hs", guarded: true, onChange: noop });
  watchGuard(m.cx);
  draw();
  sw();
  await m.advance(GUARD_MS * 2);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 1);
  // Covered: held, and quiet about it for a while (who covers it isn't asked yet).
  clear = false;
  await m.advance(100);
  draw();
  sw();
  await m.advance(HINT_MS - 300);
  assert.equal(guardHint(), null);
  assert.equal(draw().find(/^Covered by/), null);
  assert.equal(asked, 0);
  // Past HINT_MS: the hint, beside the button and the switch, in muted footnote.
  const before = m.cx.notified;
  await m.advance(400);
  assert.ok(m.cx.notified > before, "redrawn with the hint");
  assert.equal(guardHint(), "Covered by Notes. Move it to use this.");
  const hint = draw().find(/^Covered by Notes\. Move it to use this\.$/);
  assert.ok(hint);
  assert.equal(hint.style("text_color"), t.muted);
  assert.ok(draw().find("h"), "the button is still there, by its id");
  assert.ok(sw().find(/^Covered by Notes/));
  // Covered by nothing Managr can name (not key, say): no hint.
  cover = null;
  await m.advance(100);
  assert.equal(guardHint(), null);
  // Clear again: the hint goes, and the wait runs as before.
  cover = "Notes";
  clear = true;
  await m.advance(100);
  assert.equal(guardHint(), null);
  assert.equal(draw().find(/^Covered by/), null);
  await m.advance(GUARD_MS * 2);
  assert.equal(guardArmed(), true);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 2);
  // Moved: every guarded control waits again.
  frame = { ...frame, x: 200 };
  await m.advance(100);
  assert.equal(guardArmed(), false, "moved: waiting again");
  draw().handlers.click({}, m.cx);
  assert.equal(done, 2, "a click just after a move doesn't land");
  await m.advance(GUARD_MS * 2);
  draw().handlers.click({}, m.cx);
  assert.equal(done, 3);
  // Standing still is no move.
  await m.advance(GUARD_MS);
  assert.equal(guardArmed(), true);
  m.fake.windowClear = () => true;
  m.fake.windowFrame = () => null;
  m.fake.windowCoveredBy = () => null;
});

test("permission: Allow can be guarded", () => {
  ui.rearmGuard();
  const allow = permission("Window access", { state: "needed", guarded: true, onAllow: noop }).find("permission-window-access-allow");
  assert.equal(allow.find("permission-window-access-allow-face").style("text_color"), t.disabled);
});

test("focus: a ring outside the control, as wide and as far as the tokens say", () => {
  const el = button("Go", { id: "f", onClick: noop });
  const room = c.focus.gap + c.focus.width;
  assert.equal(el.style("p"), room);
  assert.equal(el.style("m"), -room, "nothing moves");
  assert.equal(el.style("rounded"), c.button.radius + room);
  const ring = el.styled("focus");
  assert.equal(ring.style("border"), c.focus.width);
  assert.equal(ring.style("border_color"), t.focus);
  assert.equal(ring.style("p"), c.focus.gap);
  assert.equal(button("Go", { id: "f", disabled: true }).states.focus, undefined);
});

test("iconButton: box, hovered, pressed, disabled and the copy check", async () => {
  let n = 0;
  const draw = (o = {}) => iconButton("copy", { id: "cp", label: "Copy", onClick: () => n++, ...o });
  const f = face(draw());
  assert.equal(f.style("size"), t.space["10"]);
  assert.equal(f.style("rounded"), t.radius.sm);
  assert.equal(f.styled("hover").style("bg"), t.hover);
  assert.equal(f.styled("active").style("bg"), t.selected);
  const glyph = () => face(draw()).findAll((e) => e.kind === "svg")[0];
  assert.equal(glyph().style("size"), c.icon.smallSize);
  assert.equal(glyph().style("text_color"), t.muted);
  assert.equal(draw().style("accessibility_label"), "Copy");
  draw().handlers.click({}, m.cx);
  assert.equal(n, 1);
  assert.equal(glyph().path, "icons/check.svg");
  assert.equal(glyph().style("text_color"), t.done);
  await m.advance(1500);
  assert.equal(glyph().path, "icons/copy.svg");
  const off = draw({ id: "cp-off", disabled: true });
  assert.equal(face(off).findAll((e) => e.kind === "svg")[0].style("text_color"), t.disabled);
  assert.equal(face(off).states.hover, undefined);
});

test("toggle: on, off and disabled", () => {
  const draw = (on, o = {}) => face2(toggle(on, { id: "sw", onChange: noop, ...o }));
  const face2 = (el) => kids(el)[0];
  const knob = (f) => kids(f)[0];
  const on = draw(true);
  assert.equal(on.style("bg"), t.accent);
  assert.equal(knob(on).style("bg"), t.onAccent);
  assert.ok("justify_end" in on.styles, "knob at the end");
  const off = draw(false);
  assert.equal(off.style("bg"), t.input);
  assert.equal(knob(off).style("bg"), t.onIcon);
  assert.ok(!("justify_end" in off.styles));
  const dis = draw(true, { disabled: true });
  assert.equal(dis.style("bg"), t.control);
  assert.equal(knob(dis).style("bg"), t.disabled);
  assert.equal(on.style("w"), c.switch.width);
  assert.equal(on.style("min_h"), c.switch.height);
  assert.equal(on.style("rounded"), c.switch.radius);
  assert.equal(on.style("px"), (c.switch.height - c.switch.knobHeight) / 2);
  assert.equal(knob(on).style("w"), c.switch.knobWidth);
  assert.equal(knob(on).style("h"), c.switch.knobHeight);
  assert.equal(on.states.hover, undefined, "no hover");
  let got;
  toggle(false, { id: "sw", onChange: (v) => (got = v) }).handlers.click({}, m.cx);
  assert.equal(got, true);
});

test("badge: a word, and the warning kind (outlined, no fill)", () => {
  const w = badge("High risk", { kind: "warning" });
  assert.equal(w.text(), "High risk");
  assert.equal(w.style("bg"), undefined);
  assert.equal(w.style("border_color"), t.warning);
  assert.equal(w.style("text_color"), t.warning);
  assert.equal(w.style("min_h"), c.badge.height);
  assert.equal(w.style("rounded"), c.badge.radius);
  assert.equal(w.style("text_size"), t.type.caption.size);
  assert.equal(badge(4, { kind: "warning" }).text(), "4");
  assert.equal(badge("Beta").style("bg"), t.alert);
  // A number written as text is still a count.
  assert.equal(badge("7").text(), "7");
});

test("row: a tag sits just after the label", () => {
  const el = row("Managr's settings", null, { subtitle: "Why", tag: badge("High risk", { kind: "warning" }) });
  assert.match(el.text(), /^Managr's settingsHigh riskWhy$/);
  assert.equal(permission("Control Terminal", { why: "x", state: "later", tag: badge("High risk", { kind: "warning" }) }).text().includes("High risk"), true);
});

test("badge: counts, 99+, dots, zero and quiet", () => {
  const b = badge(3);
  assert.equal(b.style("bg"), t.alert);
  assert.equal(b.style("text_color"), t.onAlert);
  assert.equal(b.style("text_size"), t.type.caption.size);
  assert.equal(b.style("font_weight"), t.type.caption.weight);
  assert.equal(b.style("min_h"), c.badge.height);
  assert.equal(b.style("min_w"), c.badge.height);
  assert.equal(b.style("px"), c.badge.paddingX);
  assert.equal(b.style("rounded"), c.badge.radius);
  assert.equal(b.text(), "3");
  assert.equal(badge(120).text(), "99+");
  assert.equal(badge(99).text(), "99");
  assert.equal(badge(3, { kind: "quiet" }).style("bg"), t.quiet);
  const dot = badge(true);
  assert.equal(dot.style("size"), c.badge.dot);
  assert.equal(dot.text(), "");
  assert.equal(badge(0).kids.length, 0);
  assert.equal(Object.keys(badge(0).styles).length, 0, "zero draws nothing");
  assert.equal(row("A", null, { action: badge(0) }).kids.length, 1, "and adds nothing to a row");
});

test("iconTile: each colour's role, glyph and box", () => {
  const roles = { blue: t.iconBlue, green: t.iconGreen, orange: t.iconOrange, purple: t.iconPurple, teal: t.iconTeal, gray: t.iconGray };
  for (const [name, fill] of Object.entries(roles)) assert.equal(iconTile("wifi", name).style("bg"), fill, name);
  assert.equal(iconTile("wifi").style("bg"), t.iconGray);
  const el = iconTile("wifi", "blue");
  assert.equal(el.style("size"), c.icon.tileSize);
  assert.equal(el.style("rounded"), c.icon.tileRadius);
  assert.equal(kids(el)[0].style("size"), c.icon.tileGlyph);
  assert.equal(kids(el)[0].style("text_color"), t.onIcon);
});

test("field: rest, focused, error and disabled", () => {
  const input = { value: () => "Build timer" };
  const el = field(input, { label: "Name", message: "Letters and digits." });
  const [label, box, message] = kids(el);
  assert.equal(label.style("text_size"), t.type.footnote.size);
  assert.equal(label.style("text_color"), t.muted);
  assert.equal(label.style("pb"), t.space["2"]);
  assert.equal(box.kind, "input");
  assert.equal(box.state, input, "the InputState rides along");
  assert.equal(box.style("bg"), t.field);
  assert.equal(box.style("border"), c.line.width);
  assert.equal(box.style("border_color"), t.input);
  assert.equal(box.style("min_h"), c.field.height);
  assert.equal(box.style("rounded"), c.field.radius);
  assert.equal(box.style("px"), c.field.paddingX);
  assert.equal(box.style("text_size"), t.type.body.size);
  assert.equal(box.style("text_color"), t.fg);
  const focus = box.styled("focus");
  assert.equal(focus.style("border"), c.focus.width);
  assert.equal(focus.style("border_color"), t.focus);
  assert.equal(focus.style("px"), c.field.paddingX - (c.focus.width - c.line.width), "text stays put");
  assert.equal(message.style("text_color"), t.dim);
  assert.equal(message.style("pt"), t.space["2"]);
  const err = field(input, { label: "Name", message: "m", error: "A name can't contain a slash." });
  assert.equal(kids(err)[1].style("border_color"), t.danger);
  assert.equal(kids(err)[1].styled("focus").style("border_color"), t.danger, "an error stays red while focused");
  assert.equal(kids(err)[2].style("text_color"), t.danger);
  assert.equal(kids(err)[2].text(), "A name can't contain a slash.");
  const off = field(input, { label: "Name", disabled: true });
  assert.notEqual(kids(off)[1].kind, "input");
  assert.equal(kids(off)[1].style("border_color"), t.border);
  assert.equal(kids(off)[1].style("text_color"), t.disabled);
  assert.equal(kids(off)[1].text(), "Build timer");
});

test("state: empty and error", () => {
  const el = state({ icon: "inbox", title: "Nothing wants you", hint: "Signals show up here.", action: button("Open Settings", { id: "s", onClick: noop }) });
  assert.equal(el.style("p"), t.space["10"]);
  assert.equal(el.style("gap"), t.space["2"]);
  const [icon, title, hint, action] = kids(el);
  assert.equal(icon.style("size"), c.icon.largeSize);
  assert.equal(icon.style("text_color"), t.dim);
  assert.equal(title.style("text_size"), t.type.label.size);
  assert.equal(title.style("font_weight"), t.type.label.weight);
  assert.equal(title.style("text_color"), t.fg);
  assert.equal(hint.style("text_size"), t.type.footnote.size);
  assert.equal(hint.style("text_color"), t.muted);
  assert.equal(action.style("mt") + t.space["2"], t.space["4"], "space 4 above the action");
  assert.equal(kids(state({ icon: "x", error: true }))[0].style("text_color"), t.danger);
});

test("permission: its four endings", () => {
  const base = { icon: "calendar", color: "orange", why: "Shows your next event" };
  const needed = permission("Calendars", { ...base, state: "needed", onAllow: noop });
  assert.equal(needed.style("min_h"), c.row.tallHeight);
  assert.equal(needed.find(/^Shows your next event$/).style("text_color"), t.muted);
  assert.equal(needed.findAll((e) => e.style("bg") === t.iconOrange).length, 1, "the tile");
  assert.equal(face(needed.find("permission-calendars-allow")).style("bg"), t.control);
  const primary = permission("Calendars", { ...base, state: "needed", primary: true, onAllow: noop });
  assert.equal(face(primary.find("permission-calendars-allow")).style("bg"), t.accent);
  const allowed = permission("Calendars", { ...base, state: "allowed" });
  const ok = allowed.find(/^Allowed$/);
  assert.equal(ok.style("text_color"), t.done);
  assert.equal(ok.style("text_size"), t.type.footnote.size);
  assert.equal(ok.findAll((e) => e.kind === "svg")[0].path, "icons/check.svg");
  const later = permission("Calendars", { ...base, state: "later" }).find(/^When needed$/);
  assert.equal(later.style("text_color"), t.dim);
  const denied = permission("Calendars", { ...base, state: "denied", onSettings: noop });
  assert.ok(denied.find("permission-calendars-settings").find(/^Open Settings…$/));
});

test("choice: at rest, chosen and hovered", () => {
  const draw = (o) => choice((mark) => ({ mark }), { id: "ch", label: "Left", onClick: noop, ...o });
  const tile = (el) => face(el);
  const picture = (el) => kids(tile(el))[0];
  const rest = draw({});
  assert.equal(tile(rest).style("p"), t.space["4"]);
  assert.equal(tile(rest).style("gap"), t.space["3"]);
  assert.equal(tile(rest).style("rounded"), t.radius.md);
  assert.equal(tile(rest).styled("hover").style("bg"), t.hover);
  assert.equal(picture(rest).style("bg"), t.field);
  assert.equal(picture(rest).style("rounded"), t.radius.sm);
  assert.equal(picture(rest).style("min_h"), 36);
  assert.equal(picture(rest).style("border"), c.line.width);
  assert.equal(picture(rest).style("border_color"), t.input);
  assert.equal(picture(rest).kids[0].mark, t.dim);
  assert.equal(rest.find(/^Left$/).style("text_color"), t.muted);
  const chosen = draw({ chosen: true });
  assert.equal(picture(chosen).style("border"), c.focus.width);
  assert.equal(picture(chosen).style("border_color"), t.focus);
  assert.equal(picture(chosen).kids[0].mark, t.accent);
  assert.equal(chosen.find(/^Left$/).style("text_color"), t.fg);
  assert.equal(chosen.find(/^Left$/).style("font_weight"), t.type.headline.weight);
  const sub = draw({ subtitle: "Moves the rail" });
  assert.equal(picture(sub).style("min_h"), 68);
  assert.equal(sub.find(/^Left$/).style("text_color"), t.fg);
  assert.equal(sub.find(/^Moves the rail$/).style("text_color"), t.muted);
  assert.ok("flex_1" in rest.styles, "tiles share the width");
});

test("every text a component draws has a line height of 1.25 times its size", () => {
  const all = [card({ title: "T", subtitle: "S" }), section({ heading: "H", note: "N" }, row("A", "B", { subtitle: "C" })), button("B", { id: "b", onClick: noop }), badge(3), state({ title: "T", hint: "H" }), field({ value: () => "" }, { label: "L", message: "M" })];
  for (const el of all) {
    for (const e of el.findAll((x) => "text_size" in x.styles)) assert.equal(e.style("line_height"), lh(e.style("text_size")));
  }
  void texts;
});
