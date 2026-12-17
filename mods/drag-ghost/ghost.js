// Where the drag ghost sits: its icon centered on the pointer, wide
// enough for "Remove" below it.
export function ghostFrame(pointer, iconSize = 40) {
  return { x: pointer.x - iconSize / 2, y: pointer.y - iconSize / 2, width: Math.max(iconSize, 80), height: iconSize + 24 };
}
