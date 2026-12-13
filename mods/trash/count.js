// Pure helpers for the Trash mod, testable in Node.

// "12 items", "1 item", "Empty".
export function describe(count) {
  if (count == null) return "";
  if (count === 0) return "Empty";
  return `${count} ${count === 1 ? "item" : "items"}`;
}

// Finder's answer (text) as a count, or null when it isn't one.
export function parseCount(text) {
  const n = Number(String(text).trim());
  return Number.isInteger(n) && n >= 0 ? n : null;
}

// A refresh interval in ms from settings, checked: the file is hand-edited.
export function interval(seconds) {
  const s = Number(seconds);
  return (Number.isFinite(s) && s >= 2 ? s : 5) * 1000;
}
