#!/usr/bin/env node
// DEVONthink's Global Inbox as signals: each document at the top of the inbox
// (a new scan, a clipped page) is a signal until it is filed or deleted.
//
//   node adapters/devonthink.js            sync once and exit
//   node adapters/devonthink.js --every 300   sync every 300 seconds
//
// The smart rule script (devonthink/sidestep-sync.scpt) runs a sync the moment
// something lands in the inbox; --every catches items filed away later.

import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { connect, done, list, put } from "../lib/signals.js";

const SOURCE = "devonthink";
const run = promisify(execFile);

// JXA: the inbox's top-level documents, without launching DEVONthink.
const JXA = `
const dt = Application("com.devon-technologies.think");
if (!dt.running()) "null";
else JSON.stringify(dt.inbox().root().children()
  .filter((r) => !["group", "smart group", "feed"].includes(r.recordType()))
  .map((r) => ({ uuid: r.uuid(), name: r.name(), type: r.recordType(),
                 added: r.additionDate().toISOString(), url: r.referenceURL() })));
`;

async function inbox() {
  const { stdout } = await run("osascript", ["-l", "JavaScript", "-e", JXA]);
  return JSON.parse(stdout);
}

async function sync(core) {
  const items = await inbox();
  if (items === null) return; // not running: leave signals as they are
  const seen = new Set();
  for (const item of items) {
    seen.add(item.uuid);
    await put(core, {
      source: SOURCE,
      id: item.uuid,
      kind: "inbox-item",
      title: item.name,
      detail: `DEVONthink inbox · ${item.type}`,
      urgency: "normal",
      thread: "devonthink-inbox",
      actions: [{ type: "open-url", label: "Open", url: item.url }],
    });
  }
  for (const sig of await list(core, SOURCE)) {
    if (!seen.has(sig.id)) await done(core, SOURCE, sig.id);
  }
  return items.length;
}

const args = process.argv.slice(2);
const every = args[0] === "--every" ? Number(args[1]) : 0;
const core = connect();
try {
  for (;;) {
    try {
      await sync(core);
    } catch (e) {
      console.error(`devonthink: ${e.message ?? e}`);
      if (!every) process.exitCode = 1;
    }
    if (!every) break;
    await new Promise((r) => setTimeout(r, every * 1000));
  }
} finally {
  core.close();
}
