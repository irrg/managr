// managr/ui: optional components for mods, drawn from theme() tokens
// (docs/design/2026-12-23/components.md §3; the API is in mods/README.md
// §6c). Drawing the same elements with the same tokens yourself looks the
// same: these are shortcuts, not the only way.
//
// Managr writes this file, unchanged, into a mod's folder as
// `managr/ui.js` whenever one of the mod's files imports "managr/ui"
// (herdr's runtime resolves that bare name to `<mod>/managr/ui.js`): into
// your mods on load and in `managr check`, into the built-ins when the app
// is built. Don't edit the copy: Managr rewrites it.
import { div, svg } from "gpui-kit";
import { h_flex, v_flex, Button, Input } from "gpui-base";
import { theme, props, tiles, openTile, closeWindow, shared, share, windowClear, windowFrame, windowCoveredBy, checking } from "managr";

// ---------------------------------------------------------------------------
// Shared pieces

// What a component knows about an element it made, for the one it's given
// to: a row grows to `actionHeight` for a button or a toggle, toggles with
// the toggle it holds, and insets the line under it past its icon. Kept
// beside the element, never on it.
const marks = new WeakMap();
function mark(el, info) {
  marks.set(el, { ...marks.get(el), ...info });
  return el;
}
const markOf = (el) => (el && typeof el === "object" ? marks.get(el) : undefined) ?? {};

// Options are a plain object; anything else is an element or text.
const isOptions = (o) => o !== null && typeof o === "object" && !Array.isArray(o) && Object.getPrototypeOf(o) === Object.prototype;

// Text in one of the type scale's styles, with its line height: 1.25 times
// the size, rounded (rule 3).
function type(el, style) {
  return el.text_size(style.size).font_weight(style.weight).line_height(`${Math.round(style.size * 1.25)}px`);
}

/** Sets an element's text in one of the type scale's styles (`theme().type.body`…), with its line height. */
export function typeset(el, style) {
  return type(el, style);
}

function glyph(name, size, color) {
  return svg(`icons/${name}.svg`).size(size).flex_none().text_color(color);
}

const text = (v) => (v === undefined || v === null ? "" : String(v));

function needId(what, id) {
  if (id === undefined || id === null || id === "") throw new Error(`managr/ui: ${what} is clickable, so it needs an id`);
}

// Keeps a click on a control from also reaching a clickable row around it.
function own(handler) {
  return (event, cx) => {
    cx?.stop_propagation?.();
    handler?.(event, cx);
  };
}

// A keyboard focus ring around `face` (§3 Focus): `c.focus.width` thick in
// `t.focus`, `c.focus.gap` outside the control, its radius the control's
// plus both (0 stays 0). The clickable part is a gpui-base Button around
// the face, padded by the ring's room and pulled back by as much, so
// nothing moves; while it has focus the padding becomes the ring.
function ringed(id, face, radius, { disabled, onClick, label }) {
  const t = theme();
  const f = t.component.focus;
  const room = f.gap + f.width;
  return Button.new(id)
    .flex()
    .flex_none()
    .p(room)
    .m(-room)
    .rounded(radius === 0 ? 0 : radius + room)
    .disabled(!!disabled)
    .when(label, (el) => el.accessibility_label(label))
    .when(!disabled, (el) => el.focus((s) => s.border(f.width).border_color(t.focus).p(f.gap)).on_click(own(onClick)))
    .child(face);
}

// ---------------------------------------------------------------------------
// Open as Window: a launchable rail item's card pops out into its tile

/** The glyph that means "open in its own window" (never `arrow-up-right`, which leaves Managr). */
export const POP_OUT_ICON = "picture-in-picture-2";

/**
 * Whether the mod `name` opens as a window from a rail card or menu: it's
 * launchable and switched on (`tiles()`), and its mod.json doesn't say
 * `"popOut": false`.
 */
export function popsOut(name) {
  if (typeof name !== "string" || !name) return false;
  const list = tiles();
  return Array.isArray(list) && list.some((m) => m?.name === name && m.popOut !== false);
}

/**
 * The card's Open as Window button, when its host asks for one
 * (`props().popOut`, the mod's name: the popover passes it for a rail
 * item that pops out); else null. `card()` puts it at the end of its
 * title row itself; a mod drawing its own title row places this there.
 * A click opens the tile (or brings it forward) and closes the card.
 */
export function popOutButton() {
  const name = props()?.popOut;
  if (typeof name !== "string" || !name) return null;
  return iconButton(POP_OUT_ICON, {
    id: "pop-out",
    label: "Open as Window",
    flush: true,
    onClick: () => {
      openTile(name);
      // Done with the card: it closes, and its item stops being lit.
      if (shared("lit") === name) share("lit", null);
      closeWindow();
    },
  });
}

// ---------------------------------------------------------------------------
// card(options, ...children)

/**
 * A popover's body: `card({ title, subtitle }, ...children)` or
 * `card(...children)`. With `bare: true`, the title and children without
 * the box, for a tile (the window has its own fill and padding) or a host
 * that draws the box. When the host passes `popOut` (a rail item's card
 * that opens as a window), the title's line ends in Open as Window
 * (popOutButton()).
 */
export function card(...args) {
  const o = isOptions(args[0]) ? args.shift() : {};
  const t = theme();
  const c = t.component;
  // The host's Open as Window, at the end of the title's line (centred
  // on it, so the line keeps its height); the subtitle keeps the width.
  const pop = popOutButton();
  const lift = -Math.max(0, (t.space["10"] - Math.round(t.type.headline.size * 1.25)) / 2);
  const title = o.title != null ? type(div(), t.type.headline).text_color(t.fg).child(text(o.title)) : null;
  const line = pop
    ? h_flex()
        .items_start()
        .gap(c.row.gap)
        .child((title ?? div()).flex_1().min_w(0))
        .child(div().flex_none().my(lift).child(pop))
    : title;
  const head =
    line || o.subtitle != null
      ? v_flex()
          .px(c.row.paddingX)
          .pt(t.space["2"])
          .when(line, (el) => el.child(line))
          .when(o.subtitle != null, (el) =>
            el.child(type(div(), t.type.footnote).text_color(t.muted).when(line, (s) => s.mt(t.space["1"])).child(text(o.subtitle))),
          )
      : null;
  // Like section(): null, undefined and false are left out.
  const kids = args.filter((k) => k !== null && k !== undefined && k !== false);
  if (o.bare) return v_flex().gap(c.section.gap).font_family(t.font).text_color(t.fg).when(head, (el) => el.child(head)).children(kids);
  return v_flex()
    .w(c.card.width)
    .px(c.card.paddingX)
    .py(c.card.paddingY)
    .gap(c.section.gap)
    .rounded(c.card.radius)
    .bg(t.surface)
    .border(c.line.width)
    .border_color(t.border)
    .font_family(t.font)
    .text_color(t.fg)
    .when(head, (el) => el.child(head))
    .children(kids);
}

// ---------------------------------------------------------------------------
// section(options, ...rows)

/**
 * Rows in a rounded group, a line between each: `section({ heading, note }, ...rows)`.
 * With `grow: true`, the section takes the height its column has left, and
 * its group grows with it (for charts: rows don't grow).
 */
export function section(...args) {
  const o = isOptions(args[0]) ? args.shift() : {};
  const t = theme();
  const c = t.component;
  const rows = args.filter((r) => r !== null && r !== undefined && r !== false);
  const group = v_flex().bg(t.raised).rounded(c.section.radius).py(c.section.paddingY).when(o.grow, (el) => el.flex_1());
  rows.forEach((r, i) => {
    if (i > 0) {
      // Past the icon of the row above, if it has one.
      const icon = markOf(rows[i - 1]).iconWidth;
      const left = icon ? c.row.paddingX + icon + c.row.gap : c.row.paddingX;
      group.child(div().h(c.line.width).ml(left).mr(c.row.paddingX).bg(t.border));
    }
    group.child(r);
  });
  return v_flex()
    .font_family(t.font)
    .when(o.grow, (el) => el.flex_1())
    .when(o.heading !== undefined, (el) =>
      el.child(type(div(), t.type.headline).px(c.row.paddingX).pb(c.section.headingGap).text_color(t.fg).child(text(o.heading))),
    )
    .child(group)
    .when(o.note !== undefined, (el) =>
      el.child(type(div(), t.type.footnote).px(c.row.paddingX).pt(c.section.headingGap).text_color(t.muted).child(text(o.note))),
    );
}

// ---------------------------------------------------------------------------
// row(label, value, options)

/**
 * Every line in a card, list, menu or sidebar. Options: `subtitle`, `icon`
 * (a name or an `iconTile()`), `action` (an element at the end), `tag`
 * (an element just after the label, such as a `badge()`), `muted`,
 * `danger`, `current`, `disabled`, `tall`, `id` and `onClick`.
 */
export function row(label, value, o = {}) {
  const t = theme();
  const c = t.component;
  const r = c.row;
  const action = o.action && !markOf(o.action).empty ? o.action : null;
  const am = markOf(action);
  // A row with a toggle toggles when any part of it is clicked.
  const flip = am.toggle && !am.toggle.disabled && !o.onClick ? (e, cx) => am.toggle.onChange?.(!am.toggle.on, cx) : null;
  const onClick = o.onClick ?? flip;
  const id = o.id ?? (flip ? `${am.toggle.id}-row` : undefined);
  const live = !!onClick && !o.disabled && !o.current;
  if (live) needId("a row", id);
  const ink = o.disabled ? t.disabled : o.muted ? t.muted : t.fg;
  const height = o.subtitle !== undefined && o.subtitle !== null ? r.tallHeight : o.tall || am.tall ? r.actionHeight : r.height;
  const icon = typeof o.icon === "string" ? glyph(o.icon, c.icon.size, o.disabled ? t.disabled : t.fg) : o.icon ?? null;
  const iconWidth = typeof o.icon === "string" ? c.icon.size : o.icon ? markOf(o.icon).iconWidth ?? c.icon.size : 0;
  const subColor = o.disabled ? t.disabled : o.danger ? t.danger : t.muted;
  // Labels never truncate while there's a value: the label keeps its
  // width and the value takes what's left, truncating first. Alone, the
  // label takes the row and truncates only when nothing else can.
  const hasValue = value !== undefined && value !== null && value !== "";
  const el = h_flex()
    .when(id, (e) => e.id(id))
    .min_h(height)
    .px(r.paddingX)
    .gap(r.gap)
    .rounded(r.radius)
    .items_center()
    .font_family(t.font)
    .text_color(ink);
  type(el, t.type.body)
    .when(o.current, (e) => e.bg(t.selected))
    .when(live, (e) => e.hover((s) => s.bg(t.hover)).active((s) => s.bg(t.selected)).on_click(onClick))
    .when(icon, (e) => e.child(icon))
    .child(
      (hasValue ? v_flex().flex_none() : v_flex().flex_1().min_w(0))
        .child(
          o.tag
            ? h_flex()
                .min_w(0)
                .items_center()
                .gap(t.space["4"])
                .child(hasValue ? div().whitespace_nowrap().child(text(label)) : div().min_w(0).truncate().child(text(label)))
                .child(o.tag)
            : hasValue
              ? div().whitespace_nowrap().child(text(label))
              : div().truncate().child(text(label)),
        )
        .when(o.subtitle !== undefined && o.subtitle !== null, (e) =>
          e.child(type(div(), t.type.footnote).truncate().text_color(subColor).child(text(o.subtitle))),
        ),
    )
    .when(hasValue, (e) => e.child(div().flex_1().min_w(0).truncate().text_right().text_color(o.disabled ? t.disabled : t.muted).child(text(value))))
    .when(action, (e) => e.child(action));
  return mark(el, iconWidth ? { iconWidth } : {});
}

// ---------------------------------------------------------------------------
// Guarded buttons (MAN-41): ones that grant, reset or install something
// work only once their window has been clear (on screen, key, nothing
// over it: windowClear()) for GUARD_MS, and go off again the moment it
// isn't, so nothing can show you one thing and have you click another.

/** How long a window must stay clear before its guarded buttons work. */
export const GUARD_MS = 500;
const GUARD_EVERY = 100;
// Since when this mod's window has been clear, or null.
let clearSince = null;
// Each guarded control by id: since when it's been drawn, the window clear
// (so one that appears under the pointer, a new page's or step's, waits
// its own GUARD_MS). Forgotten whenever the window isn't clear.
const shownSince = new Map();
// Guarded controls drawn held last time, for the redraw as they arm.
const held = new Set();
// Guarded controls drawn since the last rearmGuard(): on screen when the
// window becomes clear, so their wait starts then.
const drawn = new Set();
/** How long a guarded control waits, its window covered, before it says what covers it. */
export const HINT_MS = 2000;
// Since when the window hasn't been clear, or null; the window's frame
// at the last sample; and the app covering it, once HINT_MS has passed.
let blockedSince = null;
let lastFrame = null;
let coveredBy = null;

// The window's frame as "x,y,w,h", or null.
function frameKey() {
  try {
    const f = windowFrame?.();
    return f ? `${f.x},${f.y},${f.width},${f.height}` : null;
  } catch {
    return null;
  }
}

function sampleGuard() {
  let clear = false;
  try {
    clear = windowClear() === true;
  } catch {
    clear = false;
  }
  // Moved (or resized): every guarded control waits again, as when the
  // window has just become clear.
  const frame = frameKey();
  const moved = frame !== null && lastFrame !== null && frame !== lastFrame;
  lastFrame = frame ?? lastFrame;
  if (!clear) {
    clearSince = null;
    shownSince.clear();
    if (blockedSince === null) blockedSince = Date.now();
  } else if (clearSince === null || moved) {
    clearSince = Date.now();
    shownSince.clear();
    for (const id of drawn) shownSince.set(id, clearSince);
  }
  if (clear) blockedSince = null;
  // Who covers it, asked only once it's waited HINT_MS with controls held.
  coveredBy = null;
  if (blockedSince !== null && held.size > 0 && Date.now() - blockedSince >= HINT_MS) {
    try {
      const by = windowCoveredBy?.();
      coveredBy = typeof by === "string" && by ? by : null;
    } catch {
      coveredBy = null;
    }
  }
}

/** What a held guarded control says beside it: null, or, once its window has been covered for HINT_MS, which app covers it. */
export function guardHint() {
  if (inCheck() || coveredBy === null) return null;
  return `Covered by ${coveredBy}. Move it to use this.`;
}

// A held guarded control with its hint under it, when there is one.
function hinted(el, holding) {
  const hint = holding ? guardHint() : null;
  if (!hint) return el;
  const t = theme();
  return v_flex()
    .flex_none()
    .items_end()
    .gap(t.space["1"])
    .child(el)
    .child(type(div(), t.type.footnote).whitespace_nowrap().text_color(t.muted).child(text(hint)));
}

const inCheck = () => checking?.() === true;

/** Whether guarded buttons work now (always in a check): the window has been clear for GUARD_MS. */
export function guardArmed() {
  if (inCheck()) return true;
  return clearSince !== null && Date.now() - clearSince >= GUARD_MS;
}

// Whether the guarded control `id` works now: the window armed, and the
// control drawn (the window clear) for GUARD_MS itself.
function controlArmed(id) {
  if (inCheck()) return true;
  if (!guardArmed()) return false;
  const since = shownSince.get(id);
  return since !== undefined && Date.now() - since >= GUARD_MS;
}

// A guarded control drawn now: noted, and whether it's held.
function drawGuarded(id) {
  drawn.add(id);
  if (clearSince !== null && !shownSince.has(id)) shownSince.set(id, Date.now());
  const off = !controlArmed(id);
  if (off) held.add(id);
  else held.delete(id);
  return off;
}

// A click on a held control: dropped, and the wait starts over, so
// clicking on and on never lands armed.
function dropClick(id) {
  sampleGuard();
  if (clearSince !== null) {
    clearSince = Date.now();
    shownSince.set(id, Date.now());
  }
}

// A guarded control's handler: run only if it's armed at the click itself
// (the last sample may be 100 ms old), else dropped.
function guard(id, act, onDrop) {
  return (event, cx) => {
    sampleGuard();
    if (!controlArmed(id)) {
      dropClick(id);
      onDrop?.();
      cx?.notify?.();
      return;
    }
    act?.(event, cx);
  };
}

/**
 * Starts the wait over for every guarded control, as if the window had
 * just become clear: call it when what's under the pointer changes (a new
 * page or step).
 */
export function rearmGuard() {
  if (clearSince !== null) clearSince = Date.now();
  shownSince.clear();
  drawn.clear();
}

/**
 * Watches this mod's window for guarded buttons: call once, from the
 * view's `init(props, cx)`. Without it, guarded buttons never work.
 */
export function watchGuard(cx) {
  clearSince = null;
  blockedSince = null;
  lastFrame = null;
  coveredBy = null;
  shownSince.clear();
  held.clear();
  drawn.clear();
  sampleGuard();
  let was = guardArmed();
  let hint = guardHint();
  cx.timer.every(GUARD_EVERY, (cx) => {
    sampleGuard();
    const now = guardArmed();
    const said = guardHint();
    // Redrawn when the window arms or goes off, a held control arms, or
    // the hint changes.
    if (now !== was || said !== hint || [...held].some((id) => controlArmed(id))) {
      was = now;
      hint = said;
      cx.notify();
    }
  });
}

// ---------------------------------------------------------------------------
// button(label, options)

// Destructive buttons waiting for their second click, by id.
const armed = new Set();

/**
 * A button. Options: `id`, `onClick`, `kind` ("quiet", "primary",
 * "destructive", "link"), `large`, `icon` (after the label), `disabled`,
 * for a destructive one `confirm`, its label after the first click, and
 * `guarded` for one that grants, resets or installs something: it works
 * only once its window has been clear for GUARD_MS (needs watchGuard(cx)),
 * drawn as disabled until then.
 */
export function button(label, o = {}) {
  const t = theme();
  const c = t.component;
  const b = c.button;
  const kind = ["primary", "destructive", "link"].includes(o.kind) ? o.kind : "quiet";
  const link = kind === "link";
  const live = !!o.onClick && !o.disabled;
  if (live) needId("a button", o.id);
  // Guarded and its window not clear long enough: drawn off, clicks dropped.
  const holding = live && o.guarded === true && !!o.id && drawGuarded(o.id);
  const waiting = kind === "destructive" && live && armed.has(o.id);
  const [rest, hover, ink] = o.disabled || holding
    ? [link ? null : t.control, null, t.disabled]
    : {
        quiet: [t.control, t.controlHover, t.fg],
        primary: [t.accent, t.accentHover, t.onAccent],
        destructive: [t.control, t.controlHover, t.danger],
        link: [null, null, t.fg],
      }[kind];
  const radius = o.large ? b.largeRadius : b.radius;
  const face = h_flex()
    .when(o.id, (e) => e.id(`${o.id}-face`))
    .flex_none()
    .items_center()
    .justify_center()
    .gap(b.gap)
    .min_h(o.large ? b.largeHeight : b.height)
    .px(link ? 0 : b.paddingX)
    .rounded(radius)
    .font_family(t.font)
    .text_color(ink)
    .whitespace_nowrap();
  type(face, t.type.label)
    .when(rest, (e) => e.bg(rest))
    .when(live && !holding && hover, (e) => e.hover((s) => s.bg(hover)).active((s) => s.bg(hover)))
    .child(text(waiting ? o.confirm ?? `${label}?` : label))
    .when(o.icon, (e) => e.child(glyph(o.icon, c.icon.smallSize, ink)));
  if (!o.id) return mark(face, { tall: true });
  const act =
    kind === "destructive"
      ? (event, cx) => {
          if (!armed.has(o.id)) {
            armed.add(o.id);
            // Its confirm, now under the pointer, waits its own GUARD_MS.
            if (o.guarded === true) shownSince.set(o.id, Date.now());
            cx?.notify?.();
            return;
          }
          armed.delete(o.id);
          o.onClick?.(event, cx);
          cx?.notify?.();
        }
      : o.onClick;
  // Asked again at the click itself: the last sample may be 100 ms old.
  const click = o.guarded === true && live ? guard(o.id, act, () => armed.delete(o.id)) : act;
  const el = ringed(o.id, face, radius, { disabled: !live, onClick: click });
  // A waiting destructive button gives up when the pointer leaves it.
  if (kind === "destructive" && live)
    el.on_hover((inside, cx) => {
      if (!inside && armed.delete(o.id)) cx?.notify?.();
    });
  return mark(hinted(el, holding), { tall: true });
}

// ---------------------------------------------------------------------------
// iconButton(icon, options)

// Copy buttons showing their check, by id: until when.
const copied = new Map();
const COPIED_MS = 1500;

/**
 * An icon alone, for Copy and similar, inside a row. Options: `id`,
 * `onClick`, `label` (what it does, for accessibility), `disabled`. A
 * `copy` button shows `check` in `t.done` for 1.5 seconds after a click.
 */
export function iconButton(icon, o = {}) {
  const t = theme();
  const c = t.component;
  const live = !!o.onClick && !o.disabled;
  if (live) needId("an icon button", o.id);
  const done = icon === "copy" && copied.has(o.id) && copied.get(o.id) > Date.now();
  const face = h_flex()
    .when(o.id, (e) => e.id(`${o.id}-face`))
    .flex_none()
    .items_center()
    .justify_center()
    .size(t.space["10"])
    .rounded(t.radius.sm)
    .when(live, (e) => e.hover((s) => s.bg(t.hover)).active((s) => s.bg(t.selected)))
    .child(glyph(done ? "check" : icon, c.icon.smallSize, o.disabled ? t.disabled : done ? t.done : t.muted));
  // flush: the glyph's own edge lines up with the content edge (values,
  // titles), its hover box reaching past it, instead of the box's padding
  // indenting it.
  const inset = (t.space["10"] - c.icon.smallSize) / 2;
  const room = c.focus.gap + c.focus.width;
  if (!o.id) return o.flush ? face.mr(-inset) : face;
  const click = (event, cx) => {
    o.onClick?.(event, cx);
    if (icon !== "copy") return;
    copied.set(o.id, Date.now() + COPIED_MS);
    cx?.notify?.();
    cx?.timer?.after(COPIED_MS, (cx2) => {
      if ((copied.get(o.id) ?? 0) <= Date.now()) copied.delete(o.id);
      (cx2 ?? cx)?.notify?.();
    });
  };
  const button = ringed(o.id, face, t.radius.sm, { disabled: !live, onClick: click, label: o.label });
  return o.flush ? button.mr(-(room + inset)) : button;
}

// ---------------------------------------------------------------------------
// toggle(on, options)

/** A switch (`switch` is a reserved word). Options: `id`, `onChange(on, cx)`, `disabled`, `guarded` (see button()). */
export function toggle(on, o = {}) {
  const t = theme();
  const s = t.component.switch;
  const live = !!o.onChange && !o.disabled;
  if (live) needId("a toggle", o.id);
  // Guarded (see button()): drawn as disabled until it works.
  const holding = live && o.guarded === true && !!o.id && drawGuarded(o.id);
  const inset = (s.height - s.knobHeight) / 2;
  const [track, knob] = o.disabled || holding ? [t.control, t.disabled] : on ? [t.accent, t.onAccent] : [t.input, t.onIcon];
  const face = h_flex()
    .flex_none()
    .items_center()
    .when(on, (e) => e.justify_end())
    .w(s.width)
    .min_h(s.height)
    .px(inset)
    .rounded(s.radius)
    .bg(track)
    .child(div().w(s.knobWidth).h(s.knobHeight).rounded(s.radius).bg(knob));
  const info = { tall: true, toggle: { id: o.id, on: !!on, onChange: o.onChange, disabled: !live } };
  if (!o.id) return mark(face, info);
  const flip = (e, cx) => o.onChange?.(!on, cx);
  const el = ringed(o.id, face, s.radius, { disabled: !live, onClick: o.guarded === true && live ? guard(o.id, flip) : flip, label: o.label }).selected(!!on);
  return mark(hinted(el, holding), info);
}

// ---------------------------------------------------------------------------
// badge(count, options)

/**
 * A count (over 99 reads `99+`), a word ("High risk"), or a dot for `true`; zero draws nothing.
 * Option `kind`: "alert" (default), "quiet", or "warning" (outlined in `warning`, no fill: a caution, never something that wants you).
 */
export function badge(count, o = {}) {
  const t = theme();
  const b = t.component.badge;
  const warning = o.kind === "warning";
  const fill = warning ? t.warning : o.kind === "quiet" ? t.quiet : t.alert;
  if (count === true) return div().flex_none().size(b.dot).rounded(b.radius).bg(fill);
  // A word in place of a count: never a number.
  const words = typeof count === "string" && count.trim() !== "" && !Number.isFinite(Number(count));
  const n = Number(count);
  if (!words && (!count || !Number.isFinite(n) || n <= 0)) return mark(div(), { empty: true });
  const el = h_flex()
    .flex_none()
    .items_center()
    .justify_center()
    .min_w(b.height)
    .min_h(b.height)
    .px(words ? b.paddingX * 2 : b.paddingX)
    .rounded(b.radius)
    .font_family(t.font);
  const look = warning ? el.border(t.component.line.width).border_color(t.warning).text_color(t.warning) : el.bg(fill).text_color(t.onAlert);
  return type(look, t.type.caption).child(words ? count : n > 99 ? "99+" : String(Math.floor(n)));
}

// ---------------------------------------------------------------------------
// iconTile(icon, color)

const TILE_COLORS = { blue: "iconBlue", green: "iconGreen", orange: "iconOrange", purple: "iconPurple", teal: "iconTeal", gray: "iconGray" };

/** An icon on a coloured square: "blue", "green", "orange", "purple", "teal" or "gray" (default). */
export function iconTile(icon, color = "gray") {
  const t = theme();
  const i = t.component.icon;
  const el = h_flex()
    .flex_none()
    .items_center()
    .justify_center()
    .size(i.tileSize)
    .rounded(i.tileRadius)
    .bg(t[TILE_COLORS[color] ?? "iconGray"])
    .child(glyph(icon, i.tileGlyph, t.onIcon));
  return mark(el, { iconWidth: i.tileSize });
}

// ---------------------------------------------------------------------------
// field(input, options)

/**
 * A text field around an `InputState` made in `init()`. Options: `label`
 * (always give one), `message`, `error`, `disabled`.
 */
export function field(input, o = {}) {
  const t = theme();
  const c = t.component;
  const f = c.field;
  const box = (el) => type(el.min_h(f.height).px(f.paddingX).rounded(f.radius).bg(t.field).border(c.line.width), t.type.body);
  let frame;
  if (o.disabled) {
    // InputState can't be disabled, so a disabled field shows its text
    // without one.
    frame = box(h_flex().items_center()).border_color(t.border).text_color(t.disabled).child(div().truncate().child(text(input?.value?.())));
  } else {
    // Focused: the outline grows to the ring's width, inward, and the
    // padding gives up as much, so the text stays put.
    const inward = f.paddingX - (c.focus.width - c.line.width);
    frame = box(Input.new(input))
      .border_color(o.error ? t.danger : t.input)
      .text_color(t.fg)
      .focus((s) => s.border(c.focus.width).border_color(o.error ? t.danger : t.focus).px(inward));
  }
  const message = o.error || o.message;
  return v_flex()
    .font_family(t.font)
    .when(o.label !== undefined, (el) => el.child(type(div(), t.type.footnote).pb(t.space["2"]).text_color(t.muted).child(text(o.label))))
    .child(frame)
    .when(message, (el) =>
      el.child(type(div(), t.type.footnote).pt(t.space["2"]).text_color(o.error ? t.danger : t.dim).child(text(message))),
    );
}

// ---------------------------------------------------------------------------
// state(options)

/** An empty or error state. Options: `icon`, `title`, `hint`, `action` (a quiet `button()`), `error`. */
export function state(o = {}) {
  const t = theme();
  const c = t.component;
  return v_flex()
    .items_center()
    .justify_center()
    .p(t.space["10"])
    .gap(t.space["2"])
    .font_family(t.font)
    .text_center()
    .when(o.icon, (el) => el.child(glyph(o.icon, c.icon.largeSize, o.error ? t.danger : t.dim)))
    .when(o.title !== undefined, (el) => el.child(type(div(), t.type.label).text_color(t.fg).child(text(o.title))))
    .when(o.hint !== undefined, (el) => el.child(type(div(), t.type.footnote).text_color(t.muted).child(text(o.hint))))
    // `space["4"]` above the action, the column's gap included.
    .when(o.action, (el) => el.child(div().mt(t.space["4"] - t.space["2"]).child(o.action)));
}

// ---------------------------------------------------------------------------
// permission(name, options)

const slug = (s) =>
  String(s)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

/**
 * A permission's row: an icon tile, the reason, and one of four endings by
 * `state`: "needed" (Allow), "allowed", "later" (When needed), "denied"
 * (Open Settings…). Options: `icon`, `color`, `why`, `state`, `primary`,
 * `onAllow`, `onSettings`, `id` (default: from the name), `guarded`
 * (Allow is a guarded button, see button()), `tag` (as row()'s).
 */
export function permission(name, o = {}) {
  const t = theme();
  const c = t.component;
  const id = o.id ?? `permission-${slug(name)}`;
  const note = (color, ...kids) => type(h_flex().flex_none().items_center().gap(t.space["2"]).text_color(color), t.type.footnote).children(kids);
  const ending =
    o.state === "allowed"
      ? note(t.done, glyph("check", c.icon.smallSize, t.done), "Allowed")
      : o.state === "later"
        ? note(t.dim, "When needed")
        : o.state === "denied"
          ? button("Open Settings…", { id: `${id}-settings`, onClick: o.onSettings })
          : button("Allow", { id: `${id}-allow`, kind: o.primary ? "primary" : "quiet", guarded: o.guarded, onClick: o.onAllow });
  return row(name, null, { icon: iconTile(o.icon ?? "lock", o.color), subtitle: o.why ?? "", action: ending, tag: o.tag });
}

// ---------------------------------------------------------------------------
// choice(picture, options)

// The picture's heights (§3 names them; no token has them).
const PICTURE = { short: 36, tall: 68 };

/**
 * One of two or three pictures to pick from; the whole tile is clickable.
 * `picture` is an element, or `(mark) => element` given the colour to draw
 * its mark in. Options: `label`, `subtitle`, `chosen`, `id`, `onClick`.
 */
export function choice(picture, o = {}) {
  const t = theme();
  const c = t.component;
  const live = !!o.onClick;
  if (live) needId("a choice", o.id);
  const sub = o.subtitle !== undefined && o.subtitle !== null;
  const drawn = typeof picture === "function" ? picture(o.chosen ? t.accent : t.dim) : picture;
  const tile = v_flex()
    .when(o.id, (e) => e.id(`${o.id}-face`))
    .w_full()
    .min_w(0)
    .p(t.space["4"])
    .gap(t.space["3"])
    .rounded(t.radius.md)
    .font_family(t.font)
    .when(live, (e) => e.hover((s) => s.bg(t.hover)))
    .child(
      div()
        .relative()
        .overflow_hidden()
        .w_full()
        .min_h(sub ? PICTURE.tall : PICTURE.short)
        .rounded(t.radius.sm)
        .bg(t.field)
        .border(o.chosen ? c.focus.width : c.line.width)
        .border_color(o.chosen ? t.focus : t.input)
        .when(drawn, (e) => e.child(drawn)),
    )
    .when(o.label !== undefined, (e) =>
      e.child(
        type(div(), t.type.body)
          .when(o.chosen, (l) => l.font_weight(t.type.headline.weight))
          .text_color(o.chosen || sub ? t.fg : t.muted)
          .child(text(o.label)),
      ),
    )
    .when(sub, (e) => e.child(type(div(), t.type.footnote).text_color(t.muted).child(text(o.subtitle))));
  if (!o.id) return tile.self_stretch().flex_1();
  // Tiles in a row (an h_flex centres them) are as tall as the tallest,
  // and fill their Button (which centres what it holds).
  return ringed(o.id, tile.self_stretch(), t.radius.md, { disabled: !live, onClick: o.onClick }).self_stretch().flex_1().min_w(0);
}
