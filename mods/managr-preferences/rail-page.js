// Preferences › Rail: where the rail sits (choice() tiles that write the
// rail's `side`, so it moves at once), hiding the Dock (the rail's opt-in
// `hide_dock`, which Managr saves and puts back, decision 0019), and setup
// again.
import { div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { section, row, button, toggle, choice } from "managr/ui";
import { settings, setSetting, openSetup } from "managr";
import { chevron } from "./parts.js";

export const EDGES = ["left", "bottom", "right"];
const NAMES = { left: "Left", bottom: "Bottom", right: "Right" };

// The rail's mark in a picture: a bar along `edge`.
function railMark(t, edge, color) {
  if (edge === "bottom") return div().absolute().bottom(t.space["2"]).left(0).right(0).flex().justify_center().child(div().w(t.space["12"]).h(t.space["2"]).rounded(t.radius.full).bg(color));
  const bar = div().absolute().top(t.space["2"]).bottom(t.space["2"]).w(t.space["2"]).rounded(t.radius.full).bg(color);
  return edge === "left" ? bar.left(t.space["2"]) : bar.right(t.space["2"]);
}

export function railPage(v, t) {
  const rail = settings("rail") ?? {};
  const edge = EDGES.includes(rail.side) ? rail.side : "right";
  const tiles = EDGES.map((e) =>
    choice((mark) => railMark(t, e, mark), {
      id: `edge-${e}`,
      label: NAMES[e],
      chosen: e === edge,
      onClick: (_e, cx) => {
        if (e !== edge) setSetting("side", e, "rail");
        cx?.notify?.();
      },
    }),
  );
  return [
    section({ heading: "Position" }, h_flex().id("edges").items_start().gap(t.space["2"]).px(t.space["2"]).children(tiles)),
    section(
      { heading: "Dock" },
      row("Hide the Dock", null, {
        subtitle: "It comes back when you turn this off or quit Managr",
        action: toggle(rail.hide_dock === true, {
          guarded: true,
          id: "hide-dock",
          onChange: (on, cx) => {
            setSetting("hide_dock", on, "rail");
            cx?.notify?.();
          },
        }),
      }),
    ),
    section(
      { heading: "Setup" },
      row("Set up again", null, {
        subtitle: "Walks through the rail, window access and the Dock",
        action: button("Open Setup", { id: "open-setup", onClick: () => openSetup() }),
      }),
    ),
    section(
      { heading: "More" },
      row("All of the rail's settings", null, {
        id: "rail-settings",
        subtitle: "Its size, margin, sections and routes",
        tall: true,
        action: chevron(t),
        onClick: (_e, cx) => v.go("mod", cx, "rail"),
      }),
    ),
  ];
}
