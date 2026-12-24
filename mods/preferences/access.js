// Whether the gear shows setup's quiet dot: window access was skipped
// (Not Now, or Set Up Later without it) and still isn't allowed. Pure, for
// Node.
export function accessSkipped(record, access) {
  return record?.windows === "skipped" && access?.status !== "allowed";
}
