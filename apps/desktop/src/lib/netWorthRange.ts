// The Overview net worth widget's ranges as a series request, and the change over the range.
import type { NetWorthSeries } from "./api";

export function rangeRequest(range: string): { grain: string; periods: number } {
  switch (range) {
    case "1m": return { grain: "week", periods: 5 };
    case "3m": return { grain: "week", periods: 13 };
    case "6m": return { grain: "month", periods: 6 };
    case "all": return { grain: "month", periods: 0 };
    default: return { grain: "month", periods: 12 };
  }
}

/** Net worth now, and its change from the start of the range (the first period's opening). */
export function rangeChange(s: NetWorthSeries | null): { now: number; change: number; pct: number | null } | null {
  const p = s?.periods ?? [];
  if (!p.length) return null;
  const now = p[p.length - 1].netWorthCents;
  const start = p[0].netWorthCents - p[0].changeCents;
  const change = now - start;
  return { now, change, pct: start !== 0 ? change / Math.abs(start) : null };
}
