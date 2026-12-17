// Headline tiles for Transactions (Design 2.0): money in and out for what's shown, what needs a category, and where most went.
import type { TxnRow } from "./api";
import { formatCents } from "./money";
import type { ScreenTile } from "./ScreenTiles.svelte";
import { groupByCategory, sumTxns } from "./txnFilter";

const whole = (c: number) => formatCents(c, { whole: true });
const lines = (n: number) => `${n} ${n === 1 ? "line" : "lines"}`;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const day = (d: string) => {
  const [y, m, dd] = d.split("-").map(Number);
  return y && m && dd ? `${MONTHS[m - 1]} ${dd}, ${y}` : d;
};
/** "Dec 17, 2025 to Dec 17, 2026 · 214 transactions" */
export function rangeText(from: string, to: string, count: number): string {
  return `${day(from)} to ${day(to)} · ${count} ${count === 1 ? "transaction" : "transactions"}`;
}

export function txnTiles(shown: TxnRow[], todo: number, review?: () => void): ScreenTile[] {
  if (!shown.length && !todo) return [];
  const t = sumTxns(shown);
  const counted = shown.filter((r) => !r.hidden);
  const top = groupByCategory(counted.filter((r) => r.amountCents < 0 && r.category))
    .filter((l) => l.category)
    .sort((a, b) => a.totalCents - b.totalCents)[0];
  return [
    { key: "in", icon: "arrow-down-right", tone: "ok", value: whole(t.inCents), label: "Money in", note: lines(counted.filter((r) => r.amountCents >= 0).length) },
    { key: "out", icon: "arrow-up-right", tone: "danger", value: whole(t.outCents), label: "Money out", note: lines(counted.filter((r) => r.amountCents < 0).length) },
    {
      key: "todo", icon: "tag", tone: todo ? "warn" : "ok", value: String(todo), label: todo === 1 ? "Needs a category" : "Need a category",
      note: todo ? "Golden learns from each one you file" : "Everything is filed", noteTone: todo ? undefined : "ok",
      ...(todo && review ? { onclick: review, action: "Review" } : {}),
    },
    top
      ? { key: "top", icon: "chart-pie-slice", tone: "info", value: whole(-top.totalCents), label: `Most went to ${top.category}`, note: t.outCents > 0 ? `${Math.round((-top.totalCents / t.outCents) * 100)}% of money out` : "" }
      : { key: "top", icon: "chart-pie-slice", tone: "info", value: "—", label: "Most went to", note: "File some spending to see" },
  ];
}
