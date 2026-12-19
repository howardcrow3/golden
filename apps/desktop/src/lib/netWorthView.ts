// The Net worth screen's numbers: history from the ledger and the plan's projection, laid out
// as one row per bar, with what the detail panel shows for each.
import type { Household, LifeEvent, NetWorthSeries, QuickPlanResult } from "./api";

/** One bar on the chart: a past period or a projected year. */
export interface NwRow {
  key: string;
  /** Axis label: "Nov", "Q4 2026", "2031". */
  label: string;
  /** Tooltip and panel heading: "November 2026", "2031, age 62". */
  head: string;
  projected: boolean;
  /** Per asset class, then per debt class (positive). */
  assets: number[];
  debts: number[];
  netWorthCents: number;
  changeCents: number;
  /** 10th and 90th percentile of net worth, for projected years. */
  lowCents?: number;
  highCents?: number;
  investableCents: number;
  incomeCents: number;
  spendingCents: number;
  taxableIncomeCents?: number;
  taxesCents?: number;
  withdrawalsCents?: number;
  year: number;
  age?: number;
}

export interface Marker {
  key: string;
  label: string;
  year: number;
  /** One letter or symbol drawn in the marker. */
  glyph: string;
}

/** Asset classes that count as investable: cash, taxable, tax-deferred and tax-free. */
export const INVESTABLE = [0, 1, 2, 3];

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG_MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** Short axis label and long heading for a period key from the engine. */
export function periodLabels(period: string, end: string): { label: string; head: string } {
  const m = /^(\d{4})-(\d{2})$/.exec(period);
  if (m) {
    const i = Number(m[2]) - 1;
    return { label: i === 0 ? `${MONTHS[i]} ${m[1].slice(2)}` : MONTHS[i], head: `${LONG_MONTHS[i]} ${m[1]}` };
  }
  const q = /^(\d{4})-Q(\d)$/.exec(period);
  if (q) return { label: `Q${q[2]} ${q[1].slice(2)}`, head: `Q${q[2]} ${q[1]}` };
  const w = /^(\d{4})-W(\d{2})$/.exec(period);
  if (w) {
    const [y, mo, d] = end.split("-").map(Number);
    return { label: `${MONTHS[mo - 1]} ${d}`, head: `Week ending ${LONG_MONTHS[mo - 1]} ${d}, ${y}` };
  }
  return { label: period, head: period };
}

const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);

/** Rows for the past periods, oldest first. */
export function historyRows(s: NetWorthSeries, birthYear?: number): NwRow[] {
  return s.periods.map((p) => {
    const { label, head } = periodLabels(p.period, p.end);
    const year = Number(p.end.slice(0, 4));
    return {
      key: p.period,
      label,
      head,
      projected: false,
      assets: p.assets,
      debts: p.debts,
      netWorthCents: p.netWorthCents,
      changeCents: p.changeCents,
      investableCents: sum(INVESTABLE.map((i) => p.assets[i] ?? 0)),
      incomeCents: p.incomeCents,
      spendingCents: p.spendingCents,
      year,
      age: birthYear ? year - birthYear : undefined,
    };
  });
}

/**
 * History rows from the first period that holds anything: months before the first statement
 * are empty and would only stretch the chart and read as "+$0 since". One row stays.
 */
export function fromFirstData(rows: NwRow[]): NwRow[] {
  const first = rows.findIndex(
    (r) => r.netWorthCents !== 0 || r.assets.some((c) => c !== 0) || r.debts.some((c) => c !== 0),
  );
  if (first <= 0) return first < 0 ? rows.slice(-1) : rows;
  return rows.slice(first);
}

/**
 * Projected years after the last past row. The plan projects investable savings; it is split
 * across the investable classes in today's proportions. Home, other assets and debts are held
 * at today's values, except a mortgage the plan knows, which is paid down evenly to zero.
 */
export function projectionRows(plan: QuickPlanResult, today: NwRow, household?: Household | null): NwRow[] {
  const startYear = today.year;
  const inv = INVESTABLE.map((i) => today.assets[i] ?? 0);
  const invTotal = sum(inv);
  const shares = invTotal > 0 ? inv.map((c) => c / invTotal) : [0, 1, 0, 0];
  const home = household?.home;
  const years = plan.years.filter((y) => y.year > startYear);
  let prev = today.netWorthCents;
  return years.map((y) => {
    const investable = y.p50Cents ?? y.balanceCents;
    const assets = today.assets.slice();
    INVESTABLE.forEach((i, k) => (assets[i] = Math.round(investable * shares[k])));
    const debts = today.debts.slice();
    if (home && home.mortgageYearsLeft > 0 && debts[1] > 0) {
      const left = Math.max(0, 1 - (y.year - startYear) / home.mortgageYearsLeft);
      debts[1] = Math.round(today.debts[1] * left);
    }
    const fixed = sum(assets) - sum(INVESTABLE.map((i) => assets[i])) - sum(debts);
    const net = investable + fixed;
    const row: NwRow = {
      key: `p${y.year}`,
      label: String(y.year),
      head: `${y.year}, age ${y.age}`,
      projected: true,
      assets,
      debts,
      netWorthCents: net,
      changeCents: net - prev,
      lowCents: y.p10Cents !== undefined ? y.p10Cents + fixed : undefined,
      highCents: y.p90Cents !== undefined ? y.p90Cents + fixed : undefined,
      investableCents: investable,
      incomeCents: (y.earnedCents ?? 0) + (y.socialSecurityCents ?? 0),
      spendingCents: y.spendingCents,
      taxableIncomeCents: y.agiCents,
      taxesCents: y.taxesCents,
      withdrawalsCents: y.withdrawalsCents,
      year: y.year,
      age: y.age,
    };
    prev = net;
    return row;
  });
}

const GLYPH: Record<string, string> = {
  retire: "R",
  million: "M",
  ss: "S",
  medicare: "+",
  rmd: "D",
  depleted: "!",
  college: "C",
  sale: "H",
  move: "→",
  event: "•",
};

/** Family timeline steps shown on the chart, with their glyph. */
const FAMILY: Record<string, string> = { retire: "R", ss_claim: "S", medicare: "+", rmd: "D", college_start: "C" };
/** Plan milestones the family timeline replaces when it is there. */
const FROM_FAMILY = new Set(["retire", "ss", "medicare", "rmd"]);

/**
 * Markers from the plan's milestones, the family timeline (Settings > Family: retirement,
 * Social Security, Medicare, RMDs and college for each person) and the household's own dated
 * events. Without a timeline, the plan's milestones and children's college years stand in.
 */
export function markers(plan: QuickPlanResult | null, household: Household | null, timeline?: LifeEvent[] | null): Marker[] {
  const out: Marker[] = [];
  const family = timeline && timeline.length ? timeline : null;
  for (const m of plan?.milestones ?? []) {
    if (family && FROM_FAMILY.has(m.key)) continue;
    out.push({ key: m.key, label: m.label, year: m.year, glyph: GLYPH[m.key] ?? "•" });
  }
  if (family) {
    for (const e of family) {
      const glyph = FAMILY[e.key];
      if (!glyph) continue;
      const label = e.label.toLowerCase().includes(e.who.toLowerCase()) ? e.label : `${e.who}: ${e.label}`;
      out.push({ key: `${e.key}-${e.whoId}`, label: `${label} (age ${e.age})`, year: e.year, glyph });
    }
  } else {
    for (const c of household?.children ?? []) {
      if (c.collegeCents > 0) out.push({ key: `college-${c.name}`, label: `${c.name || "Child"} starts college`, year: c.birthYear + 18, glyph: GLYPH.college });
    }
  }
  if (household?.home?.sellYear) out.push({ key: "sale", label: "Sell the home", year: household.home.sellYear, glyph: GLYPH.sale });
  if (household?.moveTo) out.push({ key: "move", label: `Move to ${household.moveTo.state}`, year: household.moveTo.year, glyph: GLYPH.move });
  for (const e of household?.events ?? []) {
    if (!e.off) out.push({ key: `event-${e.label}-${e.year}`, label: e.label, year: e.year, glyph: e.label.trim().charAt(0).toUpperCase() || GLYPH.event });
  }
  return out.sort((a, b) => a.year - b.year || a.label.localeCompare(b.label));
}

/** The detail panel's lines for one row; null values show as a dash. */
export interface PanelLine {
  label: string;
  cents?: number | null;
  rate?: number | null;
  tone?: "in" | "out" | "net";
}

export function panelLines(r: NwRow, previous?: NwRow): PanelLine[] {
  const rate = (a: number | undefined, b: number | undefined) => (a !== undefined && b ? a / b : null);
  const saved = r.incomeCents - r.spendingCents;
  const lines: PanelLine[] = [
    { label: "Net worth", cents: r.netWorthCents, tone: "net" },
    { label: "Change in net worth", cents: r.changeCents, tone: "net" },
    { label: "Investable assets", cents: r.investableCents },
  ];
  if (r.projected) {
    lines.push(
      { label: "Withdrawals", cents: r.withdrawalsCents ?? null },
      { label: "Withdrawal rate", rate: rate(r.withdrawalsCents, previous?.investableCents) },
    );
  }
  lines.push({ label: "Income", cents: r.incomeCents, tone: "in" });
  if (r.projected) {
    lines.push(
      { label: "Taxable income", cents: r.taxableIncomeCents ?? null, tone: "in" },
      { label: "Taxes", cents: r.taxesCents ?? null },
      { label: "Effective tax rate", rate: rate(r.taxesCents, r.taxableIncomeCents) },
    );
  }
  lines.push({ label: "Spending", cents: r.spendingCents, tone: "out" });
  if (!r.projected) lines.push({ label: "Saved", cents: saved });
  lines.push({ label: "Savings rate", rate: r.incomeCents > 0 ? saved / r.incomeCents : null });
  return lines;
}

/** Tax treatment of the investable money: taxable (cash and brokerage), tax-deferred, tax-free. */
export function taxMix(r: NwRow): { label: string; cents: number }[] {
  return [
    { label: "Taxable", cents: (r.assets[0] ?? 0) + (r.assets[1] ?? 0) },
    { label: "Tax-deferred", cents: r.assets[2] ?? 0 },
    { label: "Tax-free", cents: r.assets[3] ?? 0 },
  ];
}

/** Compact axis dollars: $1.2M, $350K, -$40K. */
export function shortDollars(cents: number): string {
  const d = cents / 100;
  const a = Math.abs(d);
  const sign = d < 0 ? "-" : "";
  if (a >= 1e6) return `${sign}$${(a / 1e6).toFixed(a >= 1e7 ? 0 : 1).replace(/\.0$/, "")}M`;
  if (a >= 1e3) return `${sign}$${Math.round(a / 1e3)}K`;
  return `${sign}$${Math.round(a)}`;
}

/** About five round axis ticks covering [lo, hi] (cents). */
export function ticks(lo: number, hi: number, count = 5): number[] {
  const span = Math.max(1, hi - lo);
  const raw = span / count;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * pow).find((s) => s >= raw) ?? raw;
  const out: number[] = [];
  for (let t = Math.floor(lo / step) * step; t <= hi + step * 0.001; t += step) out.push(Math.round(t));
  return out;
}

/** Default number of past periods for each grain. */
export const DEFAULT_PERIODS: Record<string, number> = { week: 26, month: 24, quarter: 12, year: 10 };

/** Fill for each asset class, from the series colors and the gold accent. */
export const ASSET_COLORS = [
  "var(--s3)",
  "var(--s1)",
  "color-mix(in srgb, var(--s1) 62%, #14235e)",
  "color-mix(in srgb, #8b6fd6 88%, var(--surface))",
  "var(--accent)",
  "color-mix(in srgb, var(--accent) 45%, var(--muted))",
];
/** Fill for each debt class. */
export const DEBT_COLORS = ["var(--s2)", "color-mix(in srgb, var(--s2) 58%, #5b1606)", "color-mix(in srgb, #d9506e 88%, var(--surface))"];

/** Which row each marker sits on: the projected year, or the last past period in that year. */
export function markerSlots(rows: NwRow[], ms: Marker[]): Map<number, Marker[]> {
  const out = new Map<number, Marker[]>();
  for (const m of ms) {
    let at = -1;
    rows.forEach((r, i) => {
      if (r.year === m.year) at = i;
    });
    if (at < 0) continue;
    const list = out.get(at) ?? [];
    list.push(m);
    out.set(at, list);
  }
  return out;
}
