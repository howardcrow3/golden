import type { NetWorthSeries, PlanSummary, SpendingPace } from "./api";
import { formatCents } from "./money";

export type Tone = "neutral" | "accent" | "ok" | "warn" | "danger" | "info";
export interface StatTile {
  key: string;
  label: string;
  value: string;
  note: string;
  noteTone: Tone;
  icon: string;
  tone: Tone;
  page: string;
  /** The one emphasis tile on the screen. */
  inverse?: boolean;
  /** Shown from Golden's starting assumptions, not the person's data. */
  example?: boolean;
}

const money = (c: number) => formatCents(c, { whole: true });
const signed = (c: number) => `${c >= 0 ? "+" : "−"}${money(Math.abs(c))}`;
const arrow = (c: number) => (c >= 0 ? "↑" : "↓");

/** The four headline tiles at the top of Overview. Any input may be missing (nothing imported yet). */
export function statTiles(nw: NetWorthSeries | null, pace: SpendingPace | null, plan: PlanSummary | null): StatTile[] {
  const periods = nw?.periods ?? [];
  const last = periods[periods.length - 1];
  const first = periods[0];
  const tiles: StatTile[] = [];

  if (last) {
    const change = last.netWorthCents - (first?.netWorthCents ?? last.netWorthCents);
    tiles.push({
      key: "net-worth", label: "Net worth", value: money(last.netWorthCents), icon: "chart-line-up", tone: "ok", page: "Net worth",
      note: periods.length > 1 ? `${arrow(change)} ${money(Math.abs(change))} this year` : "Your first month",
      noteTone: periods.length > 1 ? (change >= 0 ? "ok" : "danger") : "neutral",
    });
    const cash = last.incomeCents - last.spendingCents;
    tiles.push({
      key: "cash", label: "Cash this month", value: signed(cash), icon: "wallet", tone: "info", page: "Cash flow",
      note: `In ${money(last.incomeCents)} · out ${money(last.spendingCents)}`, noteTone: cash >= 0 ? "ok" : "danger",
    });
  } else {
    tiles.push({ key: "net-worth", label: "Net worth", value: "$0", icon: "chart-line-up", tone: "ok", page: "Net worth", note: "Add an account to start", noteTone: "neutral" });
    tiles.push({ key: "cash", label: "Cash this month", value: "$0", icon: "wallet", tone: "info", page: "Cash flow", note: "Import a statement to see it", noteTone: "neutral" });
  }

  if (pace && (pace.thisTotal > 0 || pace.lastSameDay > 0)) {
    const diff = pace.thisTotal - pace.lastSameDay;
    tiles.push({
      key: "spent", label: "Spent so far this month", value: money(pace.thisTotal), icon: "shopping-bag", tone: "accent", page: "Cash flow",
      note: pace.lastSameDay > 0 ? `${money(Math.abs(diff))} ${diff > 0 ? "more" : "less"} than last month by now` : "Nothing to compare yet",
      noteTone: pace.lastSameDay > 0 ? (diff > 0 ? "warn" : "ok") : "neutral",
    });
  } else {
    tiles.push({ key: "spent", label: "Spent so far this month", value: "$0", icon: "shopping-bag", tone: "accent", page: "Cash flow", note: "No spending yet", noteTone: "neutral" });
  }

  if (plan?.example) {
    // No plan of their own yet: a success rate for an empty household would be made up.
    tiles.push({
      key: "plan", label: "Your plan", value: "Set up", icon: "island", tone: "accent", page: "Retirement",
      note: "Enter your savings and income to see your odds", noteTone: "neutral", inverse: true, example: true,
    });
  } else if (plan) {
    const pct = Math.round(Math.max(0, Math.min(1, plan.successRate)) * 100);
    tiles.push({
      key: "plan", label: plan.retireAge ? `Retire at ${plan.retireAge}` : "Your plan", value: `${pct}%`, icon: "island", tone: "accent", page: "Retirement",
      note: `chance the money lasts to ${plan.horizonAge}`, noteTone: "neutral", inverse: true,
    });
  }
  return tiles;
}
