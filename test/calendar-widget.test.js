import { test } from "node:test";
import assert from "node:assert/strict";
import { today, clock, rows, next, until } from "../mods/calendar/day.js";
import { mainSize } from "../mods/calendar/day.js";

const at = (h, m = 0) => new Date(2026, 11, 10, h, m).getTime() / 1000;

test("today runs midnight to midnight", () => {
  const { from, to } = today(new Date(2026, 11, 10, 15, 30));
  assert.equal(from, at(0));
  assert.equal(to - from, 24 * 3600);
});

test("clock is short", () => {
  assert.equal(clock(at(9, 30)), "9:30 AM");
  assert.equal(clock(at(12)), "12 PM");
  assert.equal(clock(at(0, 5)), "12:05 AM");
});

test("rows know past, now and later", () => {
  const list = [
    { title: "Holiday", allDay: true, start: at(0), end: at(24) },
    { title: "Standup", allDay: false, start: at(9), end: at(9, 15) },
    { title: "Review", allDay: false, start: at(14), end: at(15) },
    { title: "Dinner", allDay: false, start: at(19), end: at(21) },
  ];
  const now = at(14, 30);
  assert.deepEqual(rows(list, now).map((r) => r.when), ["allDay", "past", "now", "later"]);
  assert.equal(rows(list, now)[0].time, "All day");
  assert.equal(next(list, now).title, "Dinner");
  assert.equal(until(at(19), now), "in 5 h");
  assert.equal(until(at(14, 55), now), "in 25 min");
});

import { shortClock, soon, weekday } from "../mods/calendar/day.js";

test("narrow tiles get short times", () => {
  assert.equal(shortClock(at(14, 30)), "2:30");
  assert.equal(shortClock(at(11)), "11");
  assert.equal(shortClock(at(0, 15)), "12:15");
  assert.equal(soon(at(14, 55), at(14, 30)), "25m");
  assert.equal(soon(at(17), at(14, 30)), "3h");
  assert.equal(soon(at(14, 30), at(14, 30)), "now");
  assert.equal(weekday(new Date(2026, 11, 11)), "FRI");
});

test("next is the soonest, whatever the order", () => {
  const now = 1000;
  const later = { title: "later", start: 5000, end: 6000, allDay: false };
  const sooner = { title: "sooner", start: 2000, end: 3000, allDay: false };
  assert.equal(next([later, sooner], now).title, "sooner");
  // Starting exactly now isn't next: it's on now.
  assert.equal(next([{ title: "on", start: now, end: 2000, allDay: false }], now), null);
  assert.equal(next([], now), null);
});

test("boundaries: starting and ending exactly now", () => {
  const now = 1000;
  const [starts, ends] = rows(
    [
      { title: "starts", start: now, end: now + 60, allDay: false },
      { title: "ends", start: now - 60, end: now, allDay: false },
    ],
    now,
  );
  assert.equal(starts.when, "now");
  assert.equal(ends.when, "past");
});

test("how soon agrees across the hour and the day", () => {
  assert.equal(until(59.4 * 60, 0), "in 59 min");
  assert.equal(soon(59.4 * 60, 0), "59m");
  assert.equal(until(59.6 * 60, 0), "in 1 h");
  assert.equal(soon(59.6 * 60, 0), "1h");
  assert.equal(until(25 * 3600, 0), null);
  assert.equal(soon(25 * 3600, 0), null);
});

test("the rail icon's main line shrinks for a time, so it fits", () => {
  assert.equal(mainSize("16"), 15);
  assert.equal(mainSize("9:30"), 12);
  assert.equal(mainSize("10:30"), 10.5);
});
