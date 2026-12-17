// Today's events as rows to draw. Kept apart from the view so it can be
// tested without herdr's runtime. Times are seconds since 1970.

/** Midnight to midnight around `now`, local time. */
export function today(now = new Date()) {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const end = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  return { from: start.getTime() / 1000, to: end.getTime() / 1000 };
}

/** "9:30", "12 PM": short, the hour alone when it's on the hour. */
export function clock(seconds) {
  const d = new Date(seconds * 1000);
  const h = d.getHours(), m = d.getMinutes();
  const h12 = h % 12 === 0 ? 12 : h % 12;
  const half = h < 12 ? "AM" : "PM";
  return m === 0 ? `${h12} ${half}` : `${h12}:${String(m).padStart(2, "0")} ${half}`;
}

/** Each event with when it is relative to now: past, now or later. All-day
 * events come first and are never past. */
export function rows(events, nowSeconds) {
  return (events ?? []).map((e) => ({
    ...e,
    when: e.allDay ? "allDay" : e.end <= nowSeconds ? "past" : e.start <= nowSeconds ? "now" : "later",
    time: e.allDay ? "All day" : clock(e.start),
  }));
}

/** The next event that hasn't started, for the title's hint: the soonest,
 * whatever order the calendars list them in. */
export function next(events, nowSeconds) {
  return (events ?? [])
    .filter((e) => !e.allDay && e.start > nowSeconds)
    .reduce((best, e) => (best === null || e.start < best.start ? e : best), null);
}

/** "in 25 min", "in 2 h", or null past a day. */
export function until(seconds, nowSeconds) {
  const min = Math.round((seconds - nowSeconds) / 60);
  if (min < 1) return "now";
  if (min < 60) return `in ${min} min`;
  const h = Math.round(min / 60);
  return h < 24 ? `in ${h} h` : null;
}

/** "MON": the weekday as Apple's Calendar icon shows it. */
export function weekday(date) {
  return ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][date.getDay()];
}

/** "2:30", "11": a time for a narrow tile, without AM/PM. */
export function shortClock(seconds) {
  const d = new Date(seconds * 1000);
  const h = d.getHours() % 12 === 0 ? 12 : d.getHours() % 12;
  const m = d.getMinutes();
  return m === 0 ? `${h}` : `${h}:${String(m).padStart(2, "0")}`;
}

/** "now", "25m", "2h": how soon, in a narrow tile's few characters; null
 * past a day, as `until`. */
export function soon(seconds, nowSeconds) {
  const min = Math.round((seconds - nowSeconds) / 60);
  if (min < 1) return "now";
  if (min < 60) return `${min}m`;
  const h = Math.round(min / 60);
  return h < 24 ? `${h}h` : null;
}

// The rail icon's main line size (at a 32 pt icon): a date's two digits
// big, a time's four or five smaller, so it stays on one line.
export function mainSize(text) {
  const n = String(text).length;
  return n <= 2 ? 15 : n <= 4 ? 12 : 10.5;
}
