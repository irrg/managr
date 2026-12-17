// Pure logic for the Menu Bar mod: tested in Node (test/menubar-widget.test.js).

// Rows to draw for a menu: each entry with its depth and path (indexes down
// through submenus). Separators (no title, no submenu) become { separator }.
// Submenus show only when their path key is in `open`.
export function rows(entries, open = new Set(), depth = 0, prefix = []) {
  const out = [];
  for (const e of entries ?? []) {
    const path = [...prefix, e.index];
    const key = path.join(".");
    if (!e.title && !e.children) {
      out.push({ separator: true, key, depth });
      continue;
    }
    const submenu = Array.isArray(e.children) && e.children.length > 0;
    out.push({ key, path, depth, title: e.title, enabled: e.enabled !== false, checked: !!e.checked, submenu, open: submenu && open.has(key) });
    if (submenu && open.has(key)) out.push(...rows(e.children, open, depth + 1, path));
  }
  // No separators at either end or twice in a row.
  return out.filter((r, i, all) => !r.separator || (i > 0 && i < all.length - 1 && !all[i - 1].separator));
}

// What the list shows for an item: its title, or its app's name.
export function label(item) {
  return item.title || item.app || item.bundle || "Item";
}

// A fingerprint of the item list, to redraw only when it changes.
export function fingerprint(items) {
  return (items ?? []).map((i) => `${i.id}:${i.title}`).join("\n");
}
