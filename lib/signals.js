// Signals in herdr-core: the shared library behind bin/sidestep-signal and the adapters.
// Talks JSON-RPC to core through `hc connect` (stdin/stdout). No dependencies.
// Format: docs/signal-format.md

import { spawn } from "node:child_process";
import { createHash } from "node:crypto";

export const INDEX = "sidestep.index";
const SOURCE_RE = /^[a-z0-9][a-z0-9-]{0,11}$/;
const RETRIES = 8;

// --- core connection ---------------------------------------------------------

// One `hc connect` process. `onNotify(msg)` hears JSON-RPC messages without an id
// (events, heartbeats, missed). `onClose(code)` runs when the connection ends.
export function connect({ onNotify, onClose } = {}) {
  const child = spawn(process.env.SIDESTEP_HC || "hc", ["connect"], { stdio: ["pipe", "pipe", "inherit"] });
  const pending = new Map();
  let nextId = 1;
  let buf = "";
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (chunk) => {
    buf += chunk;
    let nl;
    while ((nl = buf.indexOf("\n")) >= 0) {
      const line = buf.slice(0, nl).trim();
      buf = buf.slice(nl + 1);
      if (!line) continue;
      const msg = JSON.parse(line);
      if (msg.id == null || !pending.has(msg.id)) {
        onNotify?.(msg);
        continue;
      }
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      msg.error ? reject(Object.assign(new Error(msg.error.message), { rpc: msg.error })) : resolve(msg.result);
    }
  });
  child.on("exit", (code) => {
    for (const { reject } of pending.values()) reject(new Error(`hc connect exited (${code})`));
    pending.clear();
    onClose?.(code);
  });
  return {
    call(method, params) {
      const id = nextId++;
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
      return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
    },
    close() {
      child.stdin.end();
    },
  };
}

const isConflict = (e) => e?.rpc?.data?.kind === "conflict";

// Read-modify-write one document, retrying on version conflicts.
// `change(value)` returns the new value (null deletes) or undefined to skip.
export async function update(core, name, change) {
  for (let i = 0; i < RETRIES; i++) {
    const { value, version } = await core.call("doc.get", { name });
    const next = change(value);
    if (next === undefined) return value;
    try {
      await core.call("doc.set", { name, value: next, version });
      return next;
    } catch (e) {
      if (!isConflict(e)) throw e;
    }
  }
  throw new Error(`gave up on ${name} after ${RETRIES} conflicts`);
}

// --- names -------------------------------------------------------------------

function key(source, id) {
  if (!SOURCE_RE.test(source)) throw new Error(`bad source ${JSON.stringify(source)}: 1-12 of a-z 0-9 -`);
  if (!id) throw new Error("missing id");
  return createHash("sha256").update(`${source}:${id}`).digest("hex").slice(0, 10);
}
export const sigName = (source, id) => `sig.${source}.${key(source, id)}`;
export const stName = (source, id) => `st.${source}.${key(source, id)}`;

// --- validation --------------------------------------------------------------

const ACTION_FIELDS = { "open-url": "url", "focus-pane": "terminal", run: "argv" };

export function check(sig) {
  for (const f of ["source", "id", "kind", "title"]) {
    if (typeof sig[f] !== "string" || !sig[f]) throw new Error(`signal needs a string "${f}"`);
  }
  if (sig.urgency && !["low", "normal", "high"].includes(sig.urgency)) throw new Error(`bad urgency ${sig.urgency}`);
  for (const a of sig.actions ?? []) {
    const need = ACTION_FIELDS[a.type];
    if (!need) throw new Error(`unknown action type ${JSON.stringify(a.type)}`);
    if (a[need] == null) throw new Error(`action ${a.type} needs "${need}"`);
  }
}

// --- operations --------------------------------------------------------------

// Write or refresh a signal. Keeps `created` from the stored copy; skips the
// write when nothing but `updated` would change.
export async function put(core, input) {
  const sig = { ...input, v: 1 };
  check(sig);
  const name = sigName(sig.source, sig.id);
  const now = new Date().toISOString();
  let changed = false;
  await update(core, name, (old) => {
    const next = { ...sig, created: old?.created ?? sig.created ?? now, updated: sig.updated ?? now };
    if (old && same(old, next)) return undefined;
    changed = true;
    return next;
  });
  if (changed) await update(core, INDEX, (idx) => ({ v: 1, signals: { ...(idx?.signals ?? {}), [name]: now } }));
  return name;
}

function same(a, b) {
  const strip = ({ updated, ...rest }) => JSON.stringify(rest, Object.keys(rest).sort());
  return strip(a) === strip(b);
}

// Settle a signal: delete it and its state, and drop it from the index.
export async function done(core, source, id) {
  const sig = sigName(source, id);
  await update(core, sig, (old) => (old == null ? undefined : null));
  await update(core, stName(source, id), (old) => (old == null ? undefined : null));
  await update(core, INDEX, (idx) => {
    if (!idx?.signals?.[sig]) return undefined;
    const { [sig]: _, ...rest } = idx.signals;
    return { v: 1, signals: rest };
  });
  return sig;
}

// Every live signal with its state, newest first. `source` narrows it.
export async function list(core, source) {
  const { value: idx } = await core.call("doc.get", { name: INDEX });
  const out = [];
  for (const name of Object.keys(idx?.signals ?? {})) {
    if (source && !name.startsWith(`sig.${source}.`)) continue;
    const { value: sig } = await core.call("doc.get", { name });
    if (!sig) continue;
    const { value: state } = await core.call("doc.get", { name: stName(sig.source, sig.id) });
    out.push({ name, ...sig, state: state ?? null });
  }
  return out.sort((a, b) => b.updated.localeCompare(a.updated));
}

export async function setState(core, source, id, flag, arg) {
  const { value } = await core.call("doc.get", { name: sigName(source, id) });
  if (value == null) throw new Error(`no signal ${source}:${id}`);
  return update(core, stName(source, id), (old) => {
    if (flag === "--clear") return old == null ? undefined : null;
    const s = { v: 1, snoozedUntil: null, dismissed: false, ...(old ?? {}) };
    if (flag === "--dismiss") s.dismissed = true;
    else if (flag === "--snooze") {
      if (!arg || Number.isNaN(Date.parse(arg))) throw new Error("--snooze needs an ISO time");
      s.snoozedUntil = new Date(arg).toISOString();
    } else throw new Error(`unknown state flag ${flag}`);
    return s;
  });
}
