// A harness for running a mod's main.js View in Node.
//
// How: a module loader hook (node:module register) points the host's
// modules elsewhere. "gpui-kit", "gpui-base" and "managr-ui" load
// test/harness-ui.js: element builders that record the tree instead of
// drawing it. "managr" loads a generated module whose every export calls
// the matching function on `fake` (below), which tests configure and
// which records each call in `calls`. The export names are read from the
// mods' own `import … from "managr"` lines, so a new host function only
// needs a fake when a test cares what it returns.
//
// Limits: no layout (elements have no bounds; tests pass them in events),
// no styling drawn (styles and hover/active/focus styles are recorded,
// harness-ui.js), no event bubbling (a fired handler
// runs alone; stop_propagation is only recorded), and one View per mount.
// Timers run on a fake clock that also drives Date.now while a mount is
// live. Module-level state in a main.js is shared between mounts.
import { register } from "node:module";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");

// Every name the mods import from "managr".
function managrNames() {
  const names = new Set();
  // Every .js file of each mod (a mod may split its views across files).
  const files = readdirSync(join(root, "mods")).flatMap((mod) => {
    const dir = join(root, "mods", mod);
    if (!existsSync(join(dir, "main.js"))) return [];
    return readdirSync(dir).filter((f) => f.endsWith(".js")).map((f) => join(dir, f));
  });
  // And managr/ui, which mods import.
  files.push(join(root, "app", "ui", "ui.js"));
  for (const file of files) {
    const src = readFileSync(file, "utf8");
    for (const m of src.matchAll(/import\s*\{([^}]*)\}\s*from\s*"managr"/g)) {
      for (const part of m[1].split(",")) {
        const name = part.trim().split(/\s+as\s+/)[0].trim();
        if (name) names.add(name);
      }
    }
  }
  return [...names];
}

const hooks = `
const ui = ${JSON.stringify(pathToFileURL(join(here, "harness-ui.js")).href)};
const names = ${JSON.stringify(managrNames())};
const uiJs = ${JSON.stringify(pathToFileURL(join(root, "app", "ui", "ui.js")).href)};
export async function resolve(spec, context, next) {
  if (spec === "gpui-kit" || spec === "gpui-base" || spec === "managr-ui") return { url: ui, shortCircuit: true };
  if (spec === "managr/ui") return { url: uiJs, shortCircuit: true };
  if (spec === "managr") return { url: "managr-fake:managr", shortCircuit: true };
  return next(spec, context);
}
export async function load(url, context, next) {
  if (url !== "managr-fake:managr") return next(url, context);
  const src = names.map((n) => "export const " + n + " = (...a) => globalThis.__managrFake.call(" + JSON.stringify(n) + ", a);").join("\\n");
  return { format: "module", source: src, shortCircuit: true };
}
`;
register("data:text/javascript," + encodeURIComponent(hooks));

import { Element } from "./harness-ui.js";

// What theme() gives with Managr's own theme, light or dark: written by
// app/src/theme.rs's tests (test/fixtures/theme.json), so it's the real
// thing. Pass it as a fake: `fakes: { theme: () => defaultTheme() }`.
export function defaultTheme(dark = true) {
  const both = JSON.parse(readFileSync(join(here, "fixtures", "theme.json"), "utf8"));
  return both[dark ? "dark" : "light"];
}

// What theme() gives `mod` (theme-reader or theme-sibling) under
// test/fixtures/scoped-theme.json, whose `mods` block has overrides for
// theme-reader only: written by app/src/theme.rs's tests
// (test/fixtures/theme-scoped.json), as the app scopes it.
export function scopedTheme(mod, dark = true) {
  const all = JSON.parse(readFileSync(join(here, "fixtures", "theme-scoped.json"), "utf8"));
  return all[mod][dark ? "dark" : "light"];
}

// Sensible defaults for the host's facts; anything else returns undefined.
function defaults() {
  return {
    // Managr's own theme, resolved, dark (as `managr check` draws).
    theme: () => defaultTheme(),
    props: () => ({}),
    settings: () => ({}),
    shared: () => undefined,
    pointer: () => ({ x: 0, y: 0 }),
    openSurfaceKey: () => null,
    // No spaces provider unless a test says so; a provider's requests
    // never come.
    provider: () => null,
    nextRequest: () => new Promise(() => {}),
    apps: () => [],
    screens: () => [],
    signals: () => [],
    agents: () => [],
    // The mod's window is on screen, key and uncovered (managr/ui's
    // guarded buttons arm GUARD_MS after it is).
    windowClear: () => true,
  };
}

// Mounts a mod's View. `fakes` overrides host functions; `state.settings`
// and `state.shared` back settings()/setSetting() and shared()/share().
export async function mount(mod, { props = {}, settings = {}, shared = {}, fakes = {}, now = 1_000_000 } = {}) {
  const clock = { now };
  const timers = [];
  const pending = new Set();
  const calls = [];
  const state = { props: { ...props }, settings: structuredClone(settings), shared: { ...shared } };
  const fake = {
    ...defaults(),
    props: () => state.props,
    settings: (name) => state.settings[name ?? mod] ?? {},
    // Into another mod's block when given one (`writes`).
    setSetting: (key, value, block) => {
      const name = typeof block === "string" ? block : mod;
      state.settings[name] = { ...state.settings[name], [key]: value };
    },
    shared: (key) => state.shared[key],
    share: (key, value) => {
      state.shared[key] = value;
    },
    ...fakes,
  };
  globalThis.__managrFake = {
    call(name, args) {
      calls.push({ name, args });
      const f = fake[name];
      return f ? f(...args) : undefined;
    },
  };
  const realNow = Date.now;
  Date.now = () => clock.now;

  const cx = {
    notified: 0,
    stopped: 0,
    clipboard: undefined,
    write_to_clipboard(text) {
      cx.clipboard = text;
    },
    notify() {
      cx.notified++;
    },
    stop_propagation() {
      cx.stopped++;
    },
    spawn(fn) {
      const p = Promise.resolve().then(() => fn(cx));
      pending.add(p);
      p.finally(() => pending.delete(p)).catch(() => {});
      return p;
    },
    timer: {
      after(ms, fn) {
        const t = { at: clock.now + ms, fn };
        timers.push(t);
        return { cancel: () => (t.done = true) };
      },
      every(ms, fn) {
        const t = { at: clock.now + ms, every: ms, fn };
        timers.push(t);
        return { cancel: () => (t.done = true) };
      },
    },
  };

  // A built-in mod by name, or a folder of the repo by path (a fixture).
  const folder = mod.includes("/") ? join(root, mod) : join(root, "mods", mod);
  const { default: View } = await import(pathToFileURL(join(folder, "main.js")).href);
  const view = new View();
  view.init(state.props, cx);
  await settle();

  // Waits for spawned work (and the work it spawns).
  async function settle() {
    // Work that waits on the host for good (a provider's nextRequest())
    // is left waiting: each round ends after a turn of the event loop.
    const turn = () => new Promise((r) => setImmediate(r));
    for (let i = 0; i < 50 && pending.size; i++) await Promise.race([Promise.allSettled([...pending]), turn()]);
    await new Promise((r) => setImmediate(r));
  }

  // Moves the clock on, running due timers in order.
  async function advance(ms) {
    const end = clock.now + ms;
    for (;;) {
      const due = timers.filter((t) => !t.done && t.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!due) break;
      clock.now = due.at;
      if (due.every) due.at += due.every;
      else due.done = true;
      due.fn(cx);
      await settle();
    }
    clock.now = end;
  }

  const render = () => view.render(cx);

  // Fires a handler on the element `which` finds in a fresh render:
  // kind is "click", "hover", "mouse_move", "mouse_down:right", …
  async function fire(which, kind, event = {}) {
    const el = typeof which === "string" ? render().find(which) : which;
    if (!el) throw new Error(`no element ${which}`);
    const h = el.handlers[kind];
    if (!h) throw new Error(`${el.idOf ?? "element"} has no ${kind} handler`);
    if (kind === "hover") h(event, cx);
    else h(event, cx);
    await settle();
  }

  // A guarded control (managr/ui's `guarded`) works once it's been drawn,
  // the window clear, for GUARD_MS: drawn, then the clock moved on that
  // long, then fired.
  async function fireArmed(which, kind, event = {}, ms = 500) {
    render();
    await advance(ms);
    return fire(which, kind, event);
  }

  return {
    view,
    cx,
    fireArmed,
    state,
    fake,
    calls,
    clock,
    render,
    fire,
    advance,
    settle,
    // Calls of one host function, as argument lists.
    called: (name) => calls.filter((c) => c.name === name).map((c) => c.args),
    unmount() {
      Date.now = realNow;
    },
  };
}

export { Element };
