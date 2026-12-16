import type { NetWorthPoint } from "./api";

/** Net worth history as CSV: month, net worth in dollars, and where the figure came from. */
export function historyCsv(points: NetWorthPoint[]): string {
  return ["Month,Net worth ($),Source", ...points.map((p) => `${p.month},${(p.netWorthCents / 100).toFixed(2)},${p.recorded ? "recorded" : "from statements"}`)].join("\n");
}
