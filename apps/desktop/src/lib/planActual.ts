// Pure helpers for the Plan vs actual screen.
import type { PlanVsActual } from "./api";

export interface ChartPoint {
  /** Milliseconds since the epoch. */
  t: number;
  plan: number;
  low: number;
  high: number;
  actual: number | null;
}

const ms = (iso: string) => Date.parse(`${iso}T00:00:00Z`);

/** Every point on the chart, oldest first: the months so far, then the plan's path ahead,
 * cut at `yearsAhead` years past the last month (or the whole plan when null). */
export function chartPoints(v: PlanVsActual, yearsAhead: number | null): ChartPoint[] {
  const pts: ChartPoint[] = v.months.map((m) => ({ t: ms(m.end), plan: m.planCents, low: m.lowCents, high: m.highCents, actual: m.actualCents }));
  const lastT = pts.length ? pts[pts.length - 1].t : ms(v.start);
  if (!pts.length) pts.push({ t: ms(v.start), plan: v.startSavingsCents, low: v.startSavingsCents, high: v.startSavingsCents, actual: null });
  const cut = yearsAhead === null ? Infinity : lastT + yearsAhead * 365.25 * 864e5;
  for (const p of v.aheadPath) {
    const t = ms(p.date);
    if (t <= lastT || t > cut) continue;
    pts.push({ t, plan: p.planCents, low: p.lowCents, high: p.highCents, actual: null });
  }
  return pts;
}

export interface Scales {
  x: (t: number) => number;
  y: (c: number) => number;
  t0: number;
  t1: number;
  max: number;
}

export function scales(pts: ChartPoint[], w: number, h: number, extra: number[] = []): Scales {
  const t0 = pts.length ? pts[0].t : 0;
  const t1 = pts.length ? pts[pts.length - 1].t : 1;
  const max = Math.max(1, ...pts.map((p) => Math.max(p.high, p.plan, p.actual ?? 0)), ...extra);
  const span = Math.max(1, t1 - t0);
  return {
    x: (t) => ((t - t0) / span) * w,
    y: (c) => h - (Math.max(0, c) / max) * h,
    t0,
    t1,
    max,
  };
}

export function line(pts: { t: number; v: number }[], s: Scales): string {
  return pts.map((p) => `${s.x(p.t).toFixed(1)},${s.y(p.v).toFixed(1)}`).join(" ");
}

/** The shaded range: along the top, back along the bottom. */
export function band(pts: ChartPoint[], s: Scales): string {
  const top = pts.map((p) => `${s.x(p.t).toFixed(1)},${s.y(p.high).toFixed(1)}`);
  const bottom = [...pts].reverse().map((p) => `${s.x(p.t).toFixed(1)},${s.y(p.low).toFixed(1)}`);
  return [...top, ...bottom].join(" ");
}

/** The headline: "ahead of the plan", "behind the plan", "on track". */
export function headline(v: PlanVsActual): string {
  switch (v.status) {
    case "ahead":
      return "ahead of the plan";
    case "behind":
      return "behind the plan";
    case "on track":
      return "on track with the plan";
    default:
      return "";
  }
}

/** Why the start date is what it is. */
export function startReason(source: PlanVsActual["startSource"]): string {
  switch (source) {
    case "chosen":
      return "the date you picked";
    case "tracking":
      return "when you started tracking progress";
    case "statements":
      return "your first statement";
    default:
      return "today, as there are no statements yet";
  }
}

/** Parse "2.5" or "2.5%" as 0.025; empty is null (the default); anything else NaN. */
export function parseRate(s: string): number | null {
  const t = s.trim().replace(/%$/, "").trim();
  if (t === "") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n / 100 : NaN;
}

/** Round gridline values for 0..max: about `n` steps of 1, 2 or 5 times a power of ten. */
export function niceTicks(max: number, n = 4): number[] {
  if (!(max > 0)) return [];
  const raw = max / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? 10 * mag;
  const out: number[] = [];
  for (let v = step; v <= max + 1e-9; v += step) out.push(v);
  return out;
}
