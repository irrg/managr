// How the rail and its apps look, by theme token (docs/design/2026-12-23/
// components.md §5 and rail-states-*.png): the panel, and an item's states:
// not running, running, frontmost, working, has news, wants you, current card.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mount, defaultTheme } from "./harness.js";

const t = defaultTheme();
const c = t.component;
const screen = { main: true, visible: { x: 0, y: 0, width: 1440, height: 900 } };

const rail = (settings = {}) =>
  mount("rail", { settings: { rail: { items: ["trash", "preferences"], ...settings }, windows: {} }, fakes: { screens: () => [screen] } });

test("the rail: its fill, outline, corners and the one shadow", async () => {
  const m = await rail();
  const panel = m.render().find("rail");
  assert.equal(panel.style("bg"), t.rail);
  assert.equal(panel.style("border"), c.line.width);
  assert.equal(panel.style("border_color"), t.border);
  assert.equal(panel.style("rounded"), c.rail.radius, "the theme's radius by default");
  assert.equal(panel.style("font_family"), t.font);
  assert.ok("shadow_md" in panel.styles);
  assert.ok(!("shadow_lg" in panel.styles));
  m.unmount();
  // A person's own radius wins (Managr lays the rest of their surface over
  // the mod.json's, in surface()).
  const own = await rail({ surface: { radius: 6 } });
  const p = own.render().find("rail");
  assert.equal(p.style("rounded"), 6);
  own.unmount();
});

const APP = "com.example.App";
const apps = ({ running = true, active = false, signals = [], name = "App", lit = null } = {}) =>
  mount("apps", {
    props: { icon: 40, side: "left", holds: "kept", section: 0, frame: { x: 0, y: 0, width: 100, height: 900 } },
    settings: { rail: { sections: [{ apps: [APP] }, { apps: [], running: true }] }, windows: {} },
    shared: { lit },
    fakes: {
      apps: () => (running ? [{ name, bundle: APP, helper: false, active, hidden: false }] : []),
      windows: () => (running ? [{ id: 7, pid: 70, bundle: APP, app: name, title: "A window", focused: active, minimized: false }] : []),
      appIcon: (b, size) => `app-icons/${b}@${size}.png`,
      appName: () => name,
      appOrder: () => [],
      route: () => null,
      signals: () => signals,
      agents: () => (name === "Herdr" ? [{ is_agent: true, activity: "working" }] : []),
    },
  });

const dotOf = (el) => el.findAll((e) => e.style("size") === c.rail.dot)[0];

test("not running: no dot; running: a dot in dim; frontmost: in fg", async () => {
  let m = await apps({ running: false });
  assert.equal(dotOf(m.render().find(`app-${APP}`)), undefined);
  m.unmount();
  m = await apps();
  let dot = dotOf(m.render().find(`app-${APP}`));
  assert.equal(dot.style("bg"), t.dim);
  assert.equal(dot.style("rounded"), t.radius.full);
  m.unmount();
  m = await apps({ active: true });
  dot = dotOf(m.render().find(`app-${APP}`));
  assert.equal(dot.style("bg"), t.fg);
  m.unmount();
});

test("has news: a quiet badge; wants you: an alert one", async () => {
  let m = await apps({ signals: [{ app: APP, id: "1", source: "s", title: "x" }, { app: APP, id: "2", source: "s", title: "y" }] });
  let badge = m.render().find(/^2$/);
  assert.equal(badge.style("bg"), t.quiet);
  assert.equal(badge.style("text_color"), t.onAlert);
  assert.equal(badge.style("text_size"), t.type.caption.size);
  m.unmount();
  m = await apps({ signals: [{ app: APP, id: "1", source: "s", title: "x", urgency: "high" }] });
  badge = m.render().find(/^1$/);
  assert.equal(badge.style("bg"), t.alert);
  m.unmount();
});

test("working: a loader in fg on a rail-coloured circle", async () => {
  const m = await apps({ name: "Herdr" });
  await m.advance(1000);
  const el = m.render().find(`app-${APP}`);
  const loader = el.findAll((e) => e.kind === "svg" && /loader/.test(e.path ?? ""))[0];
  assert.ok(loader, "a loader");
  assert.equal(loader.style("size"), c.icon.smallSize);
  assert.equal(loader.style("text_color"), t.fg);
  const circle = el.findAll((e) => e.kids.includes(loader))[0];
  assert.equal(circle.style("bg"), t.rail);
  assert.equal(circle.style("rounded"), t.radius.full);
  m.unmount();
});

test("current card: the selected wash behind the glyph", async () => {
  let m = await apps();
  assert.equal(m.render().find(`app-${APP}`).findAll((e) => e.style("bg") === t.selected).length, 0);
  m.unmount();
  m = await apps({ lit: APP });
  await m.advance(33);
  assert.equal(m.render().find(`app-${APP}`).findAll((e) => e.style("bg") === t.selected).length, 1);
  m.unmount();
});
