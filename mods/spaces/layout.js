// Pure layout for the spaces, testable in Node.

// A list in twos: the lines across the rail when wrapped (columns on the
// bottom, rows on a side), in order. As the rail's inPairs.
export function inPairs(list) {
  const out = [];
  for (let i = 0; i < list.length; i += 2) out.push(list.slice(i, i + 2));
  return out;
}
