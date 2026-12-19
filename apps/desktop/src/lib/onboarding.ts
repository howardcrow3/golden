// Staged setup on the screen side: which sidebar screens each stage opens, the "New" marks, and
// the numbers the reveals show. The stages and answers themselves live in the app (fin-app onboarding).
import type { NavItem, Page } from "./navTree";
import type { NetWorthPoint, PeriodRow, Recurring } from "./api";
import { billRows } from "./setup/setupData";

export const SETUP_PAGE = "Set up Golden" as const;

/** The stage that has to be finished before a screen opens in the sidebar. 0: open from the start.
 *  A stage's own work opens when it starts: tidying (stage 2) uses Recurring and Transactions,
 *  the household (stage 3) uses Loans. */
const OPENS_AFTER: Partial<Record<Page, number>> = {
  Documents: 0,
  "All accounts": 1,
  Banks: 0,
  "Set up Golden": 0,
  Overview: 1,
  "Net worth": 1,
  Transactions: 1,
  Recurring: 1,
  Categories: 1,
  Investments: 1,
  Loans: 1,
  Ask: 1,
  "Cash flow": 2,
  Budget: 2,
  Reports: 2,
};

/** Everything not listed (the plan screens) opens when setup is finished. */
export function opensAfter(p: Page): number {
  return OPENS_AFTER[p] ?? 3;
}

/** Whether a sidebar item is still locked while `stage` is being worked on (4 = setup done). */
export function isLocked(i: NavItem, stage: number): boolean {
  return stage <= opensAfter(i.page);
}

/** The screens that the stage just finished (stage - 1) opened. */
export function justOpened(items: NavItem[], stage: number): NavItem[] {
  return items.filter((i) => stage > 1 && opensAfter(i.page) === stage - 1);
}

const SEEN_KEY = "golden.nav.seen";
export function loadSeen(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(SEEN_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
export function markSeen(seen: string[], label: string): string[] {
  if (seen.includes(label)) return seen;
  const next = [...seen, label];
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify(next));
  } catch {
    /* not remembered, still shown as seen for now */
  }
  return next;
}

/** "New" beside a screen the last finished stage opened, until it's opened once. */
export function isNew(i: NavItem, stage: number, seen: string[]): boolean {
  return stage > 1 && opensAfter(i.page) === stage - 1 && !seen.includes(i.label);
}

// ---- Reveal figures ----

/** Stage 1: net worth today and how it moved since the first statement. */
export function netWorthReveal(points: NetWorthPoint[]): { nowCents: number; changeCents: number; since: string } | null {
  if (points.length === 0) return null;
  const first = points[0];
  const last = points[points.length - 1];
  return { nowCents: last.netWorthCents, changeCents: last.netWorthCents - first.netWorthCents, since: first.month };
}

/** Subscriptions and bills going out, as a monthly total. */
export function monthlyOut(rec: Recurring[]): { count: number; monthlyCents: number } {
  // Transfers (card payments, moves to savings) aren't bills, and pay is money in.
  const out = billRows(rec);
  return { count: out.length, monthlyCents: Math.round(out.reduce((a, r) => a - r.yearlyCents, 0) / 12) };
}

/** Stage 2: an average month from the last full months: in, out and what's left. */
export function cashFlowReveal(rows: PeriodRow[]): { months: number; inCents: number; outCents: number; leftCents: number; savedShare: number } | null {
  const used = rows.filter((r) => r.count > 0);
  if (used.length === 0) return null;
  const avg = (f: (r: PeriodRow) => number) => Math.round(used.reduce((a, r) => a + f(r), 0) / used.length);
  const inCents = avg((r) => r.incomeCents);
  const outCents = avg((r) => Math.abs(r.spendingCents));
  const leftCents = inCents - outCents;
  return { months: used.length, inCents, outCents, leftCents, savedShare: inCents > 0 ? leftCents / inCents : 0 };
}

/** "March 2024" from "2024-03". */
export function monthName(ym: string): string {
  const [y, m] = ym.split("-").map(Number);
  if (!y || !m) return ym;
  return `${["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][m - 1]} ${y}`;
}

/** A point on the stage 3 chart: history (from statements) or projection with its likely range. */
export interface ChartPoint {
  x: number;
  cents: number;
  lowCents?: number;
  highCents?: number;
  projected: boolean;
  label: string;
}

/** Lay out history and projection side by side: history takes `pastShare` of the width, however
 *  few months it covers, so both directions read. Returns SVG paths in a w by h box. */
export function revealPaths(past: ChartPoint[], future: ChartPoint[], w: number, h: number, pastShare = 0.25) {
  const all = [...past, ...future];
  const max = Math.max(1, ...all.map((p) => Math.max(p.cents, p.highCents ?? p.cents)));
  const min = Math.min(0, ...all.map((p) => Math.min(p.cents, p.lowCents ?? p.cents)));
  const y = (c: number) => Math.round((h - ((c - min) / (max - min)) * h) * 10) / 10;
  const split = future.length ? (past.length ? w * pastShare : 0) : w;
  const r = (n: number) => Math.round(n * 10) / 10;
  const line = (pts: [number, number][]) => pts.map(([a, b], i) => `${i ? "L" : "M"}${r(a)},${b}`).join(" ");
  const pastPts = past.map((p, i): [number, number] => [past.length > 1 ? (i / (past.length - 1)) * split : split, y(p.cents)]);
  // The projection starts from today's point, so the two lines meet.
  const last = past[past.length - 1];
  const fut = future.length && last ? [{ ...last, lowCents: last.cents, highCents: last.cents }, ...future] : future;
  const fx = (i: number) => split + (fut.length > 1 ? (i / (fut.length - 1)) * (w - split) : 0);
  const futPts = fut.map((p, i): [number, number] => [fx(i), y(p.cents)]);
  const band = fut.length
    ? line([...fut.map((p, i): [number, number] => [fx(i), y(p.highCents ?? p.cents)]), ...fut.map((p, i): [number, number] => [fx(i), y(p.lowCents ?? p.cents)]).reverse()]) + " Z"
    : "";
  const offset = fut.length - future.length;
  return { past: line(pastPts), future: line(futPts), band, split, y, today: pastPts[pastPts.length - 1] ?? null, at: (i: number) => futPts[i + offset] ?? null };
}

/** Short money for chart labels: $3.7M, $612K. */
export function shortMoney(cents: number): string {
  const d = cents / 100;
  const a = Math.abs(d);
  const s = d < 0 ? "-" : "";
  if (a >= 1e6) return `${s}$${(a / 1e6).toFixed(a >= 1e7 ? 0 : 1)}M`;
  if (a >= 1e3) return `${s}$${Math.round(a / 1e3)}K`;
  return `${s}$${Math.round(a)}`;
}
