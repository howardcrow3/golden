import type { QuickPlanResult } from "./api";

export interface DeltaLine {
  key: "success" | "middle" | "tax" | "runsOut" | "heirs";
  label: string;
  before: string;
  after: string;
  /** Whether the change is good news for the plan, bad news, or neither. */
  tone: "good" | "bad" | "same";
}

const pct = (r: number) => `${Math.round(r * 100)}%`;
const money = (c: number) => {
  const d = Math.round(Math.abs(c) / 100);
  return `${c < 0 ? "-" : ""}$${d.toLocaleString("en-US")}`;
};

/** Lifetime taxes over every year of the plan. */
export function lifetimeTax(r: QuickPlanResult): number {
  return r.years.reduce((n, y) => n + (y.taxesCents ?? 0), 0);
}

/**
 * What changed between two plan results, biggest news first. Money changes under a dollar
 * per $1,000 and success changes under half a point are left out as noise.
 */
export function planDelta(before: QuickPlanResult, after: QuickPlanResult): DeltaLine[] {
  const out: DeltaLine[] = [];
  const toneOf = (d: number, goodWhenUp: boolean): DeltaLine["tone"] => (d === 0 ? "same" : d > 0 === goodWhenUp ? "good" : "bad");
  const moneyMoved = (a: number, b: number) => Math.abs(a - b) >= Math.max(100, Math.abs(a) / 1000);

  const ds = Math.round(after.successRate * 100) - Math.round(before.successRate * 100);
  if (Math.abs(after.successRate - before.successRate) >= 0.005 && ds !== 0) {
    out.push({ key: "success", label: "Chance the money lasts", before: pct(before.successRate), after: pct(after.successRate), tone: toneOf(ds, true) });
  }
  if (before.depletedYear !== after.depletedYear) {
    const text = (y: number | null) => (y ? `runs out in ${y}` : "lasts");
    const b = before.depletedYear ?? Infinity;
    const a = after.depletedYear ?? Infinity;
    out.push({ key: "runsOut", label: "On the average path the money", before: text(before.depletedYear), after: text(after.depletedYear), tone: toneOf(a - b, true) });
  }
  if (moneyMoved(before.p50Cents, after.p50Cents)) {
    out.push({ key: "middle", label: "Middle outcome at the end", before: money(before.p50Cents), after: money(after.p50Cents), tone: toneOf(after.p50Cents - before.p50Cents, true) });
  }
  const tb = lifetimeTax(before);
  const ta = lifetimeTax(after);
  if (moneyMoved(tb, ta)) {
    out.push({ key: "tax", label: "Lifetime taxes", before: money(tb), after: money(ta), tone: toneOf(ta - tb, false) });
  }
  const hb = before.legacy?.netToHeirsCents;
  const ha = after.legacy?.netToHeirsCents;
  if (hb != null && ha != null && moneyMoved(hb, ha)) {
    out.push({ key: "heirs", label: "Left to heirs after tax", before: money(hb), after: money(ha), tone: toneOf(ha - hb, true) });
  }
  return out;
}
