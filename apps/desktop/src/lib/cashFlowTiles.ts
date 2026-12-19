// Headline tiles and card groups for the Cash flow screen (Design 2.0).
import type { CategoryRow, PeriodRow } from "./api";
import type { Grain } from "./grain";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";

const whole = (c: number) => formatCents(c, { whole: true });
const pct = (part: number, of: number) => (of > 0 ? Math.round((part / of) * 100) : 0);

/** Came in, went out, you kept (the dark tile) and periods in the black, over the periods with activity. */
export function cashFlowTiles(rows: PeriodRow[], grain: Grain): StatTile[] {
  const active = rows.filter((r) => r.count > 0);
  if (!active.length) return [];
  const inc = active.reduce((s, r) => s + r.incomeCents, 0);
  const out = active.reduce((s, r) => s + r.spendingCents, 0);
  const net = inc - out;
  const span = active.length === 1 ? `in ${active[0].period}` : `over ${active.length} ${grain}s`;
  const black = active.filter((r) => r.netCents >= 0).length;
  const worst = active.reduce((w, r) => (r.netCents < w.netCents ? r : w), active[0]);
  return [
    { key: "in", icon: "arrow-down", tone: "ok", value: whole(inc), label: "Came in", note: span },
    { key: "out", icon: "arrow-up", tone: "danger", value: whole(out), label: "Went out", note: inc > 0 ? `${pct(out, inc)}% of what came in` : span },
    {
      key: "kept", icon: "piggy-bank", inverse: true, value: whole(net), label: net < 0 ? "You spent more than came in" : "You kept",
      note: inc > 0 ? `${pct(net, inc)}% of what came in` : span,
    },
    {
      key: "black", icon: "calendar-check", tone: "accent", value: `${black} of ${active.length}`, label: `${grain[0].toUpperCase()}${grain.slice(1)}s in the black`,
      note: worst.netCents < 0 ? `${periodLabel(worst.period, grain)} ran ${whole(-worst.netCents)} short` : "Every one came out ahead",
      noteTone: worst.netCents < 0 ? "warn" : "ok",
    },
  ];
}

/** "Month by month", "Week by week". */
export function byTitle(grain: Grain): string {
  return `${grain[0].toUpperCase()}${grain.slice(1)} by ${grain}`;
}

/** Each category's share of a side's total, as whole percent. */
export function shares(rows: CategoryRow[]): Map<string, number> {
  const total = rows.reduce((s, r) => s + Math.max(0, r.cents), 0);
  return new Map(rows.map((r) => [r.category, pct(Math.max(0, r.cents), total)]));
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** Short axis label: "2026-01" by month is "Jan '26"; other periods are kept as the engine names them. */
export function periodLabel(period: string, grain: Grain): string {
  const m = /^(\d{4})-(\d{2})$/.exec(period);
  if (grain !== "month" || !m) return period;
  return `${MONTHS[Number(m[2]) - 1]} '${m[1].slice(2)}`;
}
