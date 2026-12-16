// Plan figures that can be charted, the chart builder's geometry and the saved chart library.
import type { YearPoint } from "./api";
import { amountsHidden } from "./money";

export type SeriesKind = "money" | "rate";
export interface Series {
  key: string;
  label: string;
  kind: SeriesKind;
  get: (y: YearPoint) => number;
}

const n = (v: number | undefined) => v ?? 0;
const effective = (y: YearPoint) => (n(y.agiCents) > 0 ? n(y.incomeTaxCents) / n(y.agiCents) : 0);

/** Every yearly figure the plan produces, in the order the picker lists them. */
export const SERIES: Series[] = [
  { key: "balance", label: "Savings and investments", kind: "money", get: (y) => y.balanceCents },
  { key: "p10", label: "Savings, bad luck (1 in 10)", kind: "money", get: (y) => n(y.p10Cents) },
  { key: "p50", label: "Savings, middle outcome", kind: "money", get: (y) => n(y.p50Cents) },
  { key: "p90", label: "Savings, good luck (1 in 10)", kind: "money", get: (y) => n(y.p90Cents) },
  { key: "earned", label: "Pay and other earned income", kind: "money", get: (y) => n(y.earnedCents) },
  { key: "ss", label: "Social Security", kind: "money", get: (y) => n(y.socialSecurityCents) },
  { key: "withdrawals", label: "Withdrawals from savings", kind: "money", get: (y) => n(y.withdrawalsCents) },
  { key: "rmd", label: "Required withdrawals (RMDs)", kind: "money", get: (y) => n(y.rmdCents) },
  { key: "spending", label: "Spending", kind: "money", get: (y) => y.spendingCents },
  { key: "medicare", label: "Medicare premiums", kind: "money", get: (y) => n(y.medicareCents) },
  { key: "taxes", label: "All taxes", kind: "money", get: (y) => y.taxesCents },
  { key: "incomeTax", label: "Income tax", kind: "money", get: (y) => n(y.incomeTaxCents) },
  { key: "agi", label: "Income on the tax return (AGI)", kind: "money", get: (y) => n(y.agiCents) },
  { key: "marginal", label: "Tax rate on the next dollar", kind: "rate", get: (y) => n(y.marginalRate) },
  { key: "effective", label: "Effective income tax rate", kind: "rate", get: effective },
];

export const seriesByKey = (k: string) => SERIES.find((s) => s.key === k);

export type ChartType = "line" | "bars" | "stacked";
export interface SavedChart {
  name: string;
  keys: string[];
  type: ChartType;
}

/** The starter library: shown until the person saves charts of their own, and always offered. */
export const STARTER_CHARTS: SavedChart[] = [
  { name: "Range of outcomes", keys: ["p10", "p50", "p90"], type: "line" },
  { name: "Where the money comes from", keys: ["earned", "ss", "withdrawals"], type: "stacked" },
  { name: "Spending and taxes", keys: ["spending", "taxes"], type: "bars" },
  { name: "Tax rates", keys: ["marginal", "effective"], type: "line" },
];

const STORE = "golden.planCharts";

export function loadCharts(store: Pick<Storage, "getItem"> | undefined = globalThis.localStorage): SavedChart[] {
  try {
    const raw = store?.getItem(STORE);
    const list = raw ? (JSON.parse(raw) as SavedChart[]) : [];
    return Array.isArray(list) ? list.filter((c) => c && typeof c.name === "string" && Array.isArray(c.keys) && c.keys.every((k) => seriesByKey(k))) : [];
  } catch {
    return [];
  }
}

export function saveCharts(list: SavedChart[], store: Pick<Storage, "setItem"> | undefined = globalThis.localStorage): void {
  try {
    store?.setItem(STORE, JSON.stringify(list));
  } catch {
    /* storage full or unavailable: the chart still shows, it just is not kept */
  }
}

/** Adds or replaces a chart by name (names are matched without regard to case). */
export function upsertChart(list: SavedChart[], c: SavedChart): SavedChart[] {
  const name = c.name.trim();
  if (!name || c.keys.length === 0) return list;
  const rest = list.filter((x) => x.name.toLowerCase() !== name.toLowerCase());
  return [...rest, { ...c, name }];
}

export const removeChart = (list: SavedChart[], name: string) => list.filter((x) => x.name !== name);

/** Money and rates cannot share one axis: keep only figures of the first figure's kind. */
export function sameKind(keys: string[]): string[] {
  const first = keys.map(seriesByKey).find(Boolean);
  return first ? keys.filter((k) => seriesByKey(k)?.kind === first.kind) : [];
}

export interface Geometry {
  max: number;
  min: number;
  lines: { key: string; points: string }[];
  bars: { key: string; x: number; y: number; w: number; h: number; year: number; value: number }[];
  ticks: { y: number; value: number }[];
  xLabels: { x: number; year: number; age: number }[];
}

/** Lays out the chosen figures over the plan's years in a width x height box (with a left gutter for labels). */
export function layout(years: YearPoint[], keys: string[], type: ChartType, width: number, height: number, gutter = 56): Geometry {
  const series = keys.map(seriesByKey).filter((s): s is Series => !!s);
  const plotW = Math.max(1, width - gutter - 24);
  const plotH = Math.max(1, height - 30);
  const vals = series.map((s) => years.map(s.get));
  let max = 0;
  let min = 0;
  if (type === "stacked") {
    years.forEach((_, i) => {
      let up = 0;
      let down = 0;
      vals.forEach((v) => (v[i] >= 0 ? (up += v[i]) : (down += v[i])));
      max = Math.max(max, up);
      min = Math.min(min, down);
    });
  } else {
    for (const v of vals) for (const x of v) { max = Math.max(max, x); min = Math.min(min, x); }
  }
  if (max === min) max = min + 1;
  const yOf = (v: number) => 10 + plotH - ((v - min) / (max - min)) * plotH;
  const step = years.length > 1 ? plotW / (years.length - 1) : 0;
  const xOf = (i: number) => gutter + (years.length > 1 ? i * step : plotW / 2);
  const lines =
    type === "line"
      ? series.map((s, k) => ({ key: s.key, points: vals[k].map((v, i) => `${xOf(i).toFixed(1)},${yOf(v).toFixed(1)}`).join(" ") }))
      : [];
  const bars: Geometry["bars"] = [];
  if (type !== "line" && years.length) {
    const slot = plotW / years.length;
    const bw = type === "stacked" ? Math.max(1, slot * 0.7) : Math.max(1, (slot * 0.8) / Math.max(1, series.length));
    years.forEach((yp, i) => {
      const x0 = gutter + i * slot + slot * (type === "stacked" ? 0.15 : 0.1);
      let up = 0;
      let down = 0;
      series.forEach((s, k) => {
        const v = vals[k][i];
        if (type === "stacked") {
          const from = v >= 0 ? up : down;
          const to = from + v;
          if (v >= 0) up = to; else down = to;
          const top = yOf(Math.max(from, to));
          bars.push({ key: s.key, x: x0, y: top, w: bw, h: Math.abs(yOf(from) - yOf(to)), year: yp.year, value: v });
        } else {
          const top = yOf(Math.max(0, v));
          bars.push({ key: s.key, x: x0 + k * bw, y: top, w: bw, h: Math.abs(yOf(0) - yOf(v)), year: yp.year, value: v });
        }
      });
    });
  }
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((f) => {
    const value = min + (max - min) * f;
    return { y: yOf(value), value };
  });
  const every = Math.max(1, Math.ceil(years.length / 8));
  const xLabels = years
    .map((y, i) => ({ x: type === "line" ? xOf(i) : gutter + (i + 0.5) * (plotW / Math.max(1, years.length)), year: y.year, age: y.age }))
    .filter((_, i) => i % every === 0);
  return { max, min, lines, bars, ticks, xLabels };
}

/** One year's figures, for the year explorer. */
export interface YearDetail {
  year: number;
  age: number;
  income: { label: string; cents: number }[];
  incomeTotal: number;
  spendingCents: number;
  medicareCents: number;
  taxesCents: number;
  incomeTaxCents: number;
  agiCents: number;
  marginalRate: number;
  effectiveRate: number;
  balanceCents: number;
  /** Balance at the end of the year before (or the same year for the first). */
  startBalanceCents: number;
  /** Withdrawals as a share of what was saved at the start of the year. */
  withdrawalRate: number | null;
  range: { p10: number; p50: number; p90: number } | null;
  leftOverCents: number;
}

export function yearDetail(years: YearPoint[], index: number): YearDetail | null {
  const y = years[index];
  if (!y) return null;
  const prev = years[index - 1];
  const income = [
    { label: "Pay and other earned income", cents: n(y.earnedCents) },
    { label: "Social Security", cents: n(y.socialSecurityCents) },
    { label: "Withdrawals from savings", cents: n(y.withdrawalsCents) },
  ];
  const incomeTotal = income.reduce((s, r) => s + r.cents, 0);
  const startBalanceCents = prev ? prev.balanceCents : y.balanceCents;
  const hasRange = y.p10Cents !== undefined && y.p90Cents !== undefined;
  return {
    year: y.year,
    age: y.age,
    income,
    incomeTotal,
    spendingCents: y.spendingCents,
    medicareCents: n(y.medicareCents),
    taxesCents: y.taxesCents,
    incomeTaxCents: n(y.incomeTaxCents),
    agiCents: n(y.agiCents),
    marginalRate: n(y.marginalRate),
    effectiveRate: effective(y),
    balanceCents: y.balanceCents,
    startBalanceCents,
    withdrawalRate: startBalanceCents > 0 && n(y.withdrawalsCents) > 0 ? n(y.withdrawalsCents) / startBalanceCents : null,
    range: hasRange ? { p10: n(y.p10Cents), p50: n(y.p50Cents), p90: n(y.p90Cents) } : null,
    leftOverCents: incomeTotal - y.spendingCents - y.taxesCents,
  };
}

/** Short money labels for axes: $1.2M, $350k, $900. */
export function shortMoney(cents: number): string {
  if (amountsHidden()) return "$•••";
  const d = cents / 100;
  const a = Math.abs(d);
  const sign = d < 0 ? "-" : "";
  if (a >= 1e6) return `${sign}$${(a / 1e6).toFixed(a >= 1e7 ? 0 : 1)}M`;
  if (a >= 1e3) return `${sign}$${Math.round(a / 1e3)}k`;
  return `${sign}$${Math.round(a)}`;
}

/** The chart's figures as CSV (plain numbers in dollars or percent, so a spreadsheet can use them). */
export function chartCsv(years: YearPoint[], keys: string[]): string {
  const series = keys.map(seriesByKey).filter((x): x is Series => !!x);
  const q = (t: string) => (/[",\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t);
  const head = ["Year", "Age", ...series.map((x) => q(x.kind === "rate" ? `${x.label} (%)` : `${x.label} ($)`))].join(",");
  const rows = years.map((y) => [y.year, y.age, ...series.map((x) => (x.kind === "rate" ? (x.get(y) * 100).toFixed(2) : (x.get(y) / 100).toFixed(2)))].join(","));
  return [head, ...rows].join("\n");
}
