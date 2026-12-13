/** A cheap first look: does this ask Golden to suggest changes rather than ask about numbers?
 * Golden checks again (crates/fin-app/src/ask_changes.rs); this only saves a round trip. */
export function looksLikeChangeRequest(q: string): boolean {
  const t = q.toLowerCase();
  const verb = ["tidy", "clean up", "cleanup", "organize", "organise", "sort out", "fix my", "suggest", "propose", "set up my", "improve my"].some((v) => t.includes(v));
  const thing = ["categor", "rule", "budget", "split", "transaction"].some((w) => t.includes(w));
  return verb && thing;
}
