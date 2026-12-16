// Music's answer to the widget's script, as plain data. Kept apart from the
// view so it can be tested without herdr's runtime.

export function parse(text) {
  const [state, title = "", artist = "", position = "0", duration = "0"] = (text ?? "").trim().split("\t");
  if (state === "closed") return { state: "closed" };
  if (state !== "playing" && state !== "paused") return { state: "stopped" };
  // AppleScript writes decimals the locale's way.
  const num = (s) => Number(String(s).replace(",", ".")) || 0;
  return { state, title, artist, position: num(position), duration: num(duration) };
}
