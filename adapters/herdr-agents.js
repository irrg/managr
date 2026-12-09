#!/usr/bin/env node
// Adapter: herdr agents → marmot signals.
//
// Follows herdr-core's event stream. An agent that is blocked (a question,
// a permission, a sign-in), errored, or done becomes a signal with a
// focus-pane action; it is settled when the agent moves on, exits or is removed.
//
//   node adapters/herdr-agents.js          follow events until stopped
//   node adapters/herdr-agents.js --once   reconcile from a snapshot and exit

import { connect, done, list, put } from "../lib/signals.js";

const SOURCE = "herdr";
const once = process.argv.includes("--once");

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

const terminals = new Map(); // address → latest record
const writer = connect();
let queue = Promise.resolve();

// Serialize writes so one terminal's flips land in order.
function sync(address) {
  queue = queue
    .then(async () => {
      const t = terminals.get(address);
      const sig = t && signalFor(t);
      if (sig) await put(writer, sig);
      else await done(writer, SOURCE, address);
    })
    .catch((e) => console.error(`herdr-agents: ${address}: ${e.message}`));
  return queue;
}

// Replace all known terminals with a snapshot and settle signals for any gone.
async function reconcile(snapshot) {
  terminals.clear();
  for (const t of snapshot) terminals.set(t.address, t);
  for (const t of snapshot) sync(t.address);
  await queue;
  for (const sig of await list(writer, SOURCE)) {
    if (!terminals.has(sig.id)) await done(writer, SOURCE, sig.id);
  }
}

function apply({ type, terminal: address, data }) {
  if (!address) return; // document events
  const t = terminals.get(address);
  switch (type) {
    case "created":
    case "restarted":
      terminals.set(address, data);
      break;
    case "removed":
      terminals.delete(address);
      break;
    case "finished":
      if (t) Object.assign(t, data, { state: "finished", status: null });
      break;
    case "status":
      if (t) Object.assign(t, data);
      break;
    case "title":
    case "labels":
      if (t) Object.assign(t, data);
      break;
    default:
      return; // size, foreground, turn, keep, lost: no signal change
  }
  sync(address);
}

let lastSeq = -1;
const events = connect({
  onNotify(msg) {
    if (msg.method === "event") {
      if (msg.params.seq <= lastSeq) return;
      lastSeq = msg.params.seq;
      apply(msg.params);
    } else if (msg.method === "missed") {
      lastSeq = msg.params.seq;
      reconcile(msg.params.terminals);
    }
  },
  onClose(code) {
    if (!once) {
      console.error(`herdr-agents: event stream closed (${code})`);
      process.exit(1);
    }
  },
});

const snap = await events.call("events.subscribe", {});
lastSeq = snap.seq;
await reconcile(snap.terminals);
console.error(`herdr-agents: watching ${terminals.size} terminals`);
if (once) {
  events.close();
  writer.close();
}
