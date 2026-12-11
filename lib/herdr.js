// What herdr agent states become as Sidestep signals. Kept apart from the
// adapter so it can be tested without herdr running.

export const SOURCE = "herdr";

// The signal an agent's state calls for, or null when it needs nothing.
export function signalFor(t) {
  const s = t.state === "live" ? t.status : null;
  if (!s) return null;
  const who = t.name || s.app || t.title || t.address;
  const what = s.msg || s.title || "";
  const base = {
    source: SOURCE,
    id: t.address,
    detail: [what, t.cwd && t.cwd.split("/").pop()].filter(Boolean).join(" · ") || undefined,
    actions: [{ type: "focus-pane", label: "Open", terminal: t.address }],
  };
  switch (s.state) {
    case "blocked":
      return { ...base, kind: s.kind || "blocked", urgency: "high", title: `${who} needs you` };
    case "error":
      return { ...base, kind: "error", urgency: "high", title: `${who} stopped on an error` };
    case "done":
      return { ...base, kind: "finished", urgency: "normal", title: `${who} finished` };
    default:
      return null;
  }
}
