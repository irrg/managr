// Contrast for Preferences › Theme: WCAG 2 contrast between the pairs of
// roles the design puts together (docs/design/2026-12-23/components.md §1
// and §3), in a theme's light and dark colours. Pure, testable in Node.

// Text is 4.5 to 1 (WCAG 1.4.3: Managr's text is under 18 pt, so none of
// it counts as large). A badge's fill against what it sits on is a shape,
// not text: 3 to 1 (WCAG 1.4.11).
export const TEXT = 4.5;
export const SHAPE = 3;

// Which roles meet: text roles on the window and on a group of rows, the
// text on a primary button and on badges, and a quiet badge on the window
// and on the rail.
export const PAIRS = [
  ...["fg", "muted", "dim", "danger", "warning", "done"].flatMap((fg) => [
    { fg, bg: "surface", min: TEXT },
    { fg, bg: "raised", min: TEXT },
  ]),
  { fg: "onAccent", bg: "accent", min: TEXT },
  { fg: "onAlert", bg: "alert", min: TEXT },
  { fg: "onAlert", bg: "quiet", min: TEXT },
  { fg: "quiet", bg: "surface", min: SHAPE },
  { fg: "quiet", bg: "rail", min: SHAPE },
];

// "#rgb", "#rgba", "#rrggbb" or "#rrggbbaa" as { r, g, b, a } (0–255, a
// 0–1), or null.
export function parseColour(s) {
  if (typeof s !== "string" || !s.startsWith("#")) return null;
  let h = s.slice(1);
  if (h.length === 3 || h.length === 4) h = [...h].map((c) => c + c).join("");
  if (h.length !== 6 && h.length !== 8) return null;
  if (!/^[0-9a-fA-F]+$/.test(h)) return null;
  const n = (i) => parseInt(h.slice(i, i + 2), 16);
  return { r: n(0), g: n(2), b: n(4), a: h.length === 8 ? n(6) / 255 : 1 };
}

// A colour laid over an opaque one.
function over(fg, bg) {
  const mix = (f, b) => f * fg.a + b * (1 - fg.a);
  return { r: mix(fg.r, bg.r), g: mix(fg.g, bg.g), b: mix(fg.b, bg.b), a: 1 };
}

// Relative luminance (WCAG 2).
export function luminance(c) {
  const lin = (v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
}

// The contrast ratio of `fg` on `bg` (colour strings), 1 to 21; a
// see-through `fg` is laid over `bg` first. Null if either doesn't read.
export function contrast(fg, bg) {
  const f = parseColour(fg);
  const b = parseColour(bg);
  if (!f || !b) return null;
  const top = f.a < 1 ? over(f, { ...b, a: 1 }) : f;
  const [x, y] = [luminance(top), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

// The pairs in a theme's colours (`{ light, dark }`, each theme()'s roles)
// that are hard to read, worst first: { fg, bg, min, ratio, appearance }
// with appearance "light", "dark" or "both" (the same in each, as in a
// theme that gives one value for both).
export function hardPairs(theme) {
  const out = [];
  for (const p of PAIRS) {
    const at = {};
    for (const side of ["light", "dark"]) {
      const roles = theme?.[side];
      if (!roles) continue;
      const ratio = contrast(roles[p.fg], roles[p.bg]);
      if (ratio !== null && ratio < p.min) at[side] = ratio;
    }
    if (at.light !== undefined && at.dark !== undefined && Math.abs(at.light - at.dark) < 0.05) out.push({ ...p, ratio: Math.min(at.light, at.dark), appearance: "both" });
    else for (const side of ["light", "dark"]) if (at[side] !== undefined) out.push({ ...p, ratio: at[side], appearance: side });
  }
  return out.sort((a, b) => a.ratio / a.min - b.ratio / b.min);
}

// A ratio in words, to one decimal: 1.5 to 1. Below `min`, it never
// rounds up to it (2.96 is 2.9, not 3).
export function ratioWords(r, min = Infinity) {
  let v = Math.round(r * 10) / 10;
  if (r < min && v >= min) v = Math.floor(r * 10) / 10;
  return `${Number.isInteger(v) ? v : v.toFixed(1)} to 1`;
}

// The warning row for a theme's hard pairs, or null: "<Theme>: N pairs are
// hard to read", and the worst one ("quiet on surface is 1.5 to 1; 3 to 1
// is readable."), saying which appearance when only one has it.
export function contrastWarning(title, pairs) {
  if (!pairs?.length) return null;
  const n = pairs.length;
  const w = pairs[0];
  const where = w.appearance === "both" ? "" : ` in ${w.appearance}`;
  return {
    title: `${title}: ${n} ${n === 1 ? "pair is" : "pairs are"} hard to read`,
    detail: `${w.fg} on ${w.bg} is ${ratioWords(w.ratio, w.min)}${where}; ${ratioWords(w.min)} is readable.`,
  };
}
