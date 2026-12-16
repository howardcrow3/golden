// Shapes for the estate report: the four-column estate flow (gross estate, kinds of asset, where
// each goes, each heir), and the plain-language insight cards.
import type { EstateReport } from "./api";
import { amountsHidden } from "./money";

/** Three significant figures: $4.32M, $564K, $6,940. Respects Hide amounts. */
export function shortMoney(cents: number): string {
  if (amountsHidden()) return "$•••••";
  const d = Math.round(cents) / 100;
  const a = Math.abs(d);
  const sign = d < 0 ? "-" : "";
  const trim = (t: string) => (t.includes(".") ? t.replace(/\.?0+$/, "") : t);
  const sig = (v: number) => trim(v >= 100 ? v.toFixed(0) : v >= 10 ? v.toFixed(1) : v.toFixed(2));
  if (a >= 1e9) return `${sign}$${sig(a / 1e9)}B`;
  if (a >= 1e6) return `${sign}$${sig(a / 1e6)}M`;
  if (a >= 1e4) return `${sign}$${sig(a / 1e3)}K`;
  return `${sign}$${Math.round(a).toLocaleString("en-US")}`;
}

export const ASSET_LABELS: Record<string, string> = {
  deferred: "Tax-deferred",
  taxable: "Taxable investments",
  roth: "Tax-free (Roth)",
  real: "Home and property",
  cash: "Cash",
};
export const ASSET_KEYS = ["deferred", "taxable", "roth", "real", "cash"] as const;

/** Where money goes, in the order the chart stacks them. */
export const DESTINATIONS: [string, string][] = [
  ["heirs", "To heirs"],
  ["charity", "Charitable giving"],
  ["heirIncomeTax", "Heirs' income tax"],
  ["federalTax", "Federal estate tax"],
  ["stateTax", "State estate tax"],
  ["inheritanceTax", "Inheritance tax"],
  ["admin", "Estate costs"],
  ["selling", "Selling costs"],
  ["debts", "Debt payoff"],
  ["finalReturn", "Final tax return"],
];

export const COLORS: Record<string, string> = {
  gross: "#c9a227",
  deferred: "var(--s1)",
  taxable: "#3aa6b9",
  roth: "var(--s3)",
  real: "#8e6cc9",
  cash: "#6d7fa6",
  heirs: "var(--s1)",
  charity: "#d9577a",
  heirIncomeTax: "#c46f3a",
  federalTax: "#b5483a",
  stateTax: "#d07a5a",
  inheritanceTax: "#e09a5f",
  admin: "#8a7a6a",
  selling: "#9aa7bd",
  debts: "#c9a227",
  finalReturn: "#c9826b",
};
const HEIR_COLORS = ["#e0a040", "#7f9a3a", "#3aa6b9", "#8e6cc9", "#d9577a", "#6d7fa6", "#c46f3a"];
export const heirColor = (i: number) => HEIR_COLORS[i % HEIR_COLORS.length];

export interface FlowNode { key: string; label: string; cents: number; color: string }
export interface FlowLink { from: string; to: string; cents: number }
export interface PlacedNode extends FlowNode { col: number; x: number; y: number; h: number; labelY: number }
export interface PlacedLink extends FlowLink { path: string; color: string }

/** The estate as columns of nodes and the links between neighbouring columns. */
export function estateColumns(r: EstateReport): { columns: FlowNode[][]; links: FlowLink[] } {
  const assets: FlowNode[] = ASSET_KEYS.map((k, i) => ({ key: k, label: ASSET_LABELS[k], cents: r.assets[i] ?? 0, color: COLORS[k] })).filter((n) => n.cents > 0);
  const dests: FlowNode[] = DESTINATIONS.map(([k, label]) => ({
    key: k,
    label,
    cents: r.links.filter((l) => l.to === k).reduce((s, l) => s + l.cents, 0),
    color: COLORS[k],
  })).filter((n) => n.cents > 0);
  const heirs: FlowNode[] = r.heirs.map((h, i) => ({ key: `heir:${i}`, label: h.name, cents: h.netCents, color: heirColor(i) })).filter((n) => n.cents > 0);
  const links: FlowLink[] = [
    ...assets.map((a) => ({ from: "gross", to: a.key, cents: a.cents })),
    ...r.links.filter((l) => l.cents > 0).map((l) => ({ from: l.from, to: l.to, cents: l.cents })),
    ...heirs.map((h) => ({ from: "heirs", to: h.key, cents: h.cents })),
  ];
  const columns = [[{ key: "gross", label: "Gross estate", cents: r.grossCents, color: COLORS.gross }], assets, dests];
  if (heirs.length) columns.push(heirs);
  return { columns, links };
}

/**
 * Place every column's nodes top to bottom at one scale, then draw each link as a ribbon that
 * leaves its source in the order of the targets and enters its target in the order of the sources,
 * so ribbons from one node never cross each other. Labels are pushed apart so small nodes stay readable.
 */
export function layoutColumns(columns: FlowNode[][], links: FlowLink[], width: number, height: number, bar = 12, gap = 10, labelGap = 34) {
  const usable = (n: number) => height - gap * Math.max(0, n - 1);
  // Room is kept for every node's 2px minimum, so tiny nodes never push a column past the bottom.
  const scale = Math.min(...columns.map((c) => Math.max(0, usable(c.length) - 2 * c.length) / Math.max(1, c.reduce((s, n) => s + n.cents, 0))));
  const step = columns.length > 1 ? (width - bar) / (columns.length - 1) : 0;
  const placed: PlacedNode[] = [];
  columns.forEach((col, ci) => {
    const used = col.reduce((s, n) => s + Math.max(2, n.cents * scale), 0) + gap * Math.max(0, col.length - 1);
    // The last column sits level with the heirs' node it comes from, the others are centred.
    let y = Math.max(0, (height - used) / 2);
    let last = -Infinity;
    for (const n of col) {
      const h = Math.max(2, n.cents * scale);
      const labelY = Math.max(y + h / 2, last + labelGap);
      last = labelY;
      placed.push({ ...n, col: ci, x: ci * step, y, h, labelY });
      y += h + gap;
    }
  });
  const at = new Map(placed.map((n) => [n.key, n]));
  const order = (k: string) => placed.findIndex((n) => n.key === k);
  const outUsed = new Map<string, number>();
  const inUsed = new Map<string, number>();
  const ribbons: PlacedLink[] = [];
  const known = links.filter((l) => at.has(l.from) && at.has(l.to) && l.cents > 0);
  // Source side in target order, target side in source order.
  const bySource = [...known].sort((a, b) => order(a.from) - order(b.from) || order(a.to) - order(b.to));
  const outY = new Map<FlowLink, number>();
  for (const l of bySource) {
    const s = at.get(l.from)!;
    const off = outUsed.get(l.from) ?? 0;
    outY.set(l, s.y + off);
    outUsed.set(l.from, off + l.cents * scale);
  }
  const byTarget = [...known].sort((a, b) => order(a.to) - order(b.to) || order(a.from) - order(b.from));
  const f = (v: number) => v.toFixed(1);
  for (const l of byTarget) {
    const s = at.get(l.from)!;
    const t = at.get(l.to)!;
    const th = l.cents * scale;
    const off = inUsed.get(l.to) ?? 0;
    inUsed.set(l.to, off + th);
    const y0 = outY.get(l)!;
    const y1 = t.y + off;
    const x0 = s.x + bar;
    const x1 = t.x;
    const m = (x0 + x1) / 2;
    const path = `M${f(x0)},${f(y0)} C${f(m)},${f(y0)} ${f(m)},${f(y1)} ${f(x1)},${f(y1)} L${f(x1)},${f(y1 + th)} C${f(m)},${f(y1 + th)} ${f(m)},${f(y0 + th)} ${f(x0)},${f(y0 + th)} Z`;
    ribbons.push({ ...l, path, color: s.col === 0 ? t.color : s.color });
  }
  const bottom = Math.max(height, ...placed.map((n) => n.labelY + 14));
  return { nodes: placed, ribbons, bottom };
}

export interface Insight { key: string; icon: string; text: string; strong: string[] }

/** Short plain-language notes, most useful first. Amounts are formatted by the caller's `fmt`. */
export function insights(r: EstateReport, fmt: (c: number) => string, pct: (x: number) => string): Insight[] {
  const out: Insight[] = [];
  if (r.grossCents <= 0) return out;
  if (r.heirsCents > 0) {
    const share = pct(r.heirsShareOfIntended);
    out.push({ key: "intended", icon: "people", text: `Your heirs receive ${share} of their intended portion.`, strong: [share] });
  }
  if (r.charityCents > 0) {
    const a = fmt(r.charityCents);
    const s = pct(r.charityCents / r.grossCents);
    out.push({ key: "charity", icon: "heart", text: `You give ${a} to charity, which is ${s} of your gross estate.`, strong: [a, s] });
  }
  if (r.givingTaxSavedCents > 0) {
    const a = fmt(r.givingTaxSavedCents);
    const g = fmt(r.charityFromDeferredCents);
    out.push({ key: "saved", icon: "heart", text: `Leaving ${g} of tax-deferred money to charity saves your heirs about ${a} in income tax.`, strong: [a, g] });
  }
  const estateTax = r.federalTaxCents + r.stateTaxCents;
  if (estateTax > 0) {
    const a = fmt(estateTax);
    out.push({ key: "estateTax", icon: "bank", text: `Estate taxes take ${a}. Giving more to charity or gifting during life would lower them.`, strong: [a] });
  } else {
    const e = fmt(r.federalExemptionCents);
    out.push({ key: "noEstateTax", icon: "bank", text: `No federal estate tax: the estate is under the ${e} exemption.`, strong: [e] });
  }
  const ira = r.heirs.reduce((s, h) => s + h.iraPerYearCents, 0);
  if (ira > 0) {
    const a = fmt(ira);
    out.push({ key: "secure", icon: "clock", text: `Heirs must empty the inherited tax-deferred accounts within ten years: about ${a} a year between them, taxed as their income.`, strong: [a] });
  }
  if (r.rothToHeirsCents > 0) {
    const a = fmt(r.rothToHeirsCents);
    out.push({ key: "roth", icon: "leaf", text: `${a} of Roth money reaches heirs free of income tax.`, strong: [a] });
  }
  if (r.stepUpGainCents > 0) {
    const a = fmt(r.stepUpGainCents);
    out.push({ key: "stepUp", icon: "leaf", text: `The step-up in basis wipes out about ${a} of untaxed gains in taxable investments.`, strong: [a] });
  }
  return out;
}
