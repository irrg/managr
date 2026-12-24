// Stand-ins for gpui-kit, gpui-base and managr-ui (see harness.js): each
// builder records its id, text, children and event handlers. Any other
// method is a style, recorded by name with its last arguments (`style(k)`
// reads the first); `hover`, `active` and `focus` record the styles their
// callback sets (`styled("hover").style("bg")`).

// Event methods and how their handler is filed.
const EVENTS = {
  on_click: (el, [fn]) => (el.handlers.click = fn),
  on_hover: (el, [fn]) => (el.handlers.hover = fn),
  on_mouse_move: (el, [fn]) => (el.handlers.mouse_move = fn),
  on_mouse_down: (el, [button, fn]) => (el.handlers[`mouse_down:${button}`] = fn),
  on_scroll_wheel: (el, [fn]) => (el.handlers.scroll_wheel = fn),
  on_size_change: (el, [fn]) => (el.handlers.size_change = fn),
  on_window_mouse_move: (el, [fn]) => (el.handlers.window_mouse_move = fn),
  on_window_mouse_up: (el, [button, fn]) => (el.handlers[`window_mouse_up:${button}`] = fn),
};

const STATES = new Set(["hover", "active", "focus"]);

export class Element {
  constructor(kind, extra = {}) {
    this.kind = kind;
    this.idOf = null;
    this.kids = [];
    this.handlers = {};
    this.styles = {};
    this.states = {};
    Object.assign(this, extra);
    return new Proxy(this, {
      get(t, k, self) {
        if (k in t) return t[k];
        if (typeof k !== "string") return undefined;
        if (EVENTS[k]) return (...a) => (EVENTS[k](t, a), self);
        if (STATES.has(k))
          return (fn) => {
            const s = new Element("state");
            fn(s);
            t.states[k] = s;
            return self;
          };
        // Style and layout: recorded.
        return (...a) => ((t.styles[k] = a), self);
      },
    });
  }
  // A style's (first) value, or undefined.
  style(k) {
    return this.styles[k]?.[0];
  }
  // The styles a state callback set, as an element (empty if none).
  styled(k) {
    return this.states[k] ?? new Element("state");
  }
  id(v) {
    this.idOf = v;
    return this;
  }
  child(c) {
    if (c !== undefined && c !== null && c !== false) this.kids.push(c);
    return this;
  }
  children(list) {
    for (const c of list ?? []) this.child(c);
    return this;
  }
  when(cond, fn) {
    return cond ? fn(this) ?? this : this;
  }
  // Every element below (and including) this one.
  *walk() {
    yield this;
    for (const c of this.kids) if (c instanceof Element || c?.walk) yield* c.walk();
  }
  // All text below this one, joined.
  text() {
    return this.kids.map((c) => (typeof c === "string" || typeof c === "number" ? String(c) : c.text())).join("");
  }
  // The element with this id, or whose own text is this (a RegExp tests text).
  find(which) {
    for (const el of this.walk()) {
      if (typeof which === "string" && el.idOf === which) return el;
      if (which instanceof RegExp && el.kids.some((c) => typeof c === "string" && which.test(c))) return el;
    }
    return null;
  }
  findAll(pred) {
    return [...this.walk()].filter(pred);
  }
  ids() {
    return [...this.walk()].map((e) => e.idOf).filter(Boolean);
  }
}

export class View {}
export const div = () => new Element("div");
export const v_flex = () => new Element("v_flex");
export const h_flex = () => new Element("h_flex");
export const svg = (path) => new Element("svg", { path });
export const image = (path) => new Element("image", { path });
export const Mod = (mod, key, props) => new Element("mod", { mod, key, props: JSON.parse(props ?? "null") });

// Text states: a value, and handlers by event (`fire` them with `emit`).
function textState(options = {}) {
  const handlers = {};
  let value = options.value ?? "";
  return {
    value: () => value,
    set_value(v) {
      value = typeof v === "string" ? v : v?.text ?? "";
    },
    on(event, fn) {
      handlers[event] = fn;
      return true;
    },
    emit: (event, cx) => handlers[event]?.({}, cx),
    focus() {},
    blur() {},
    release: () => true,
  };
}
export const EditorState = { new: (options) => textState(options) };
export const Editor = { new: (state) => new Element("editor", { state }) };
export const InputState = { new: (options) => textState(options) };
export const Input = { new: (state) => new Element("input", { state }) };
// gpui-base's unstyled Button: identified by its id.
export const Button = { new: (id) => new Element("button").id(id) };
