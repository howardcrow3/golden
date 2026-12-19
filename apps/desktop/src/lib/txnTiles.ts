// Headline tiles for Transactions (Design 2.0): money in and out for what's shown, what needs a category, and where most went.
import type { TxnRow } from "./api";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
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

export function txnTiles(shown: TxnRow[], todo: number, review?: () => void): StatTile[] {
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

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
/** A day header: "Today · Wed, Dec 16", "Yesterday · Tue, Dec 15", "Sun, Dec 13", with the year when it isn't this year's. */
export function dayHeading(day: string, today: string): string {
  const t = Date.parse(`${day}T00:00:00Z`);
  if (Number.isNaN(t)) return day;
  const d = new Date(t);
  const ago = Math.round((Date.parse(`${today}T00:00:00Z`) - t) / 86_400_000);
  const name = `${WEEKDAYS[d.getUTCDay()]}, ${MONTHS[d.getUTCMonth()]} ${d.getUTCDate()}${day.slice(0, 4) === today.slice(0, 4) ? "" : `, ${day.slice(0, 4)}`}`;
  return ago === 0 ? `Today · ${name}` : ago === 1 ? `Yesterday · ${name}` : name;
}
/** A day's net, signed: "+$4,052.11", "-$92.79". Hidden lines don't count. */
export function dayTotal(rows: TxnRow[]): string {
  const n = rows.filter((r) => !r.hidden).reduce((s, r) => s + r.amountCents, 0);
  return `${n > 0 ? "+" : ""}${formatCents(n)}`;
}
