// Signals that belong to no app on the rail. They're rare, so they get no
// row of their own: the gear shows a dot and its card lists them.

/** The signals without an `app`, in the order the bus gives (most urgent
 * first). */
export function orphans(signals) {
  return (signals ?? []).filter((s) => !s.app);
}

/** A cheap fingerprint, so the gear redraws only when the list changes. */
export function fingerprint(list) {
  return list.map((s) => `${s.source}:${s.id}:${s.updated}`).join("|");
}
