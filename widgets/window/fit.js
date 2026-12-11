// How big to draw a window's picture in the popover. Kept apart from the view
// so it can be tested without herdr's runtime.

/** Fits a width × height picture in a box, keeping its shape and never
 * enlarging it past its own size. */
export function fit(width, height, maxWidth, maxHeight) {
  if (!(width > 0 && height > 0)) return { width: maxWidth, height: 0 };
  const scale = Math.min(maxWidth / width, maxHeight / height, 1);
  return { width: Math.round(width * scale), height: Math.round(height * scale) };
}
