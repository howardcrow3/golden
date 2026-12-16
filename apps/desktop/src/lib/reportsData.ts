// Shapes for the Reports screen: donut slices, period bounds and the money-flow map, from category totals.
import type { CategoryRow } from "./api";
import type { Grain } from "./grain";
import type { FlowNode, YearFlow } from "./sankey";

/** Mid-tone colours that read on both the light and dark paper. The first three are the kit's series colours. */
export const PALETTE = ["var(--s1)", "var(--s2)", "var(--s3)", "#c9a227", "#8e6cc9", "#d9577a", "#3aa6b9", "#7f9a3a", "#c46f3a", "#6d7fa6"];
export const OTHER_COLOR = "#9a9286";

export interface Slice { category: string; cents: number; share: number; color: string; other?: boolean }

/** The biggest categories, largest first, with the rest folded into "Everything else". */
export function slices(rows: CategoryRow[], max = 10): Slice[] {
  const pos = rows.filter((r) => r.cents > 0).sort((a, b) => b.cents - a.cents || a.category.localeCompare(b.category));
  const total = pos.reduce((n, r) => n + r.cents, 0);
  if (total <= 0) return [];
  const keep = pos.length > max ? pos.slice(0, max - 1) : pos;
  const rest = pos.slice(keep.length).reduce((n, r) => n + r.cents, 0);
  const out: Slice[] = keep.map((r, i) => ({ category: r.category, cents: r.cents, share: r.cents / total, color: PALETTE[i % PALETTE.length] }));
  if (rest > 0) out.push({ category: "Everything else", cents: rest, share: rest / total, color: OTHER_COLOR, other: true });
  return out;
}

export interface Arc { slice: Slice; path: string }

/** Donut arcs around (cx, cy). A single slice draws as a full ring. */
export function arcs(s: Slice[], cx: number, cy: number, outer: number, inner: number, gapDeg = 1.2): Arc[] {
  const pt = (r: number, a: number) => `${(cx + r * Math.sin(a)).toFixed(2)},${(cy - r * Math.cos(a)).toFixed(2)}`;
  if (s.length === 1) {
    const ring = (r: number, sweep: 0 | 1) => `M${pt(r, 0)} A${r},${r} 0 1 ${sweep} ${pt(r, Math.PI)} A${r},${r} 0 1 ${sweep} ${pt(r, 0)}`;
    return [{ slice: s[0], path: `${ring(outer, 1)} ${ring(inner, 0)} Z` }];
  }
  const gap = (gapDeg * Math.PI) / 180;
  let a = 0;
  return s.map((slice) => {
    const sweep = slice.share * Math.PI * 2;
    const a0 = a + (sweep > gap * 2 ? gap / 2 : 0);
    const a1 = a + sweep - (sweep > gap * 2 ? gap / 2 : 0);
    a += sweep;
    const large = a1 - a0 > Math.PI ? 1 : 0;
    const path = `M${pt(outer, a0)} A${outer},${outer} 0 ${large} 1 ${pt(outer, a1)} L${pt(inner, a1)} A${inner},${inner} 0 ${large} 0 ${pt(inner, a0)} Z`;
    return { slice, path };
  });
}

const iso = (d: Date) => d.toISOString().slice(0, 10);

/** First and last day of the week (Monday start), month, quarter or year holding `day`, shifted by `offset` periods. */
export function periodBounds(day: string, grain: Grain, offset = 0): { from: string; to: string; day: string } {
  const d = new Date(`${day}T00:00:00Z`);
  let from: Date;
  let to: Date;
  if (grain === "week") {
    const dow = (d.getUTCDay() + 6) % 7;
    from = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate() - dow + offset * 7));
    to = new Date(Date.UTC(from.getUTCFullYear(), from.getUTCMonth(), from.getUTCDate() + 6));
  } else {
    const months = grain === "month" ? 1 : grain === "quarter" ? 3 : 12;
    const startMonth = grain === "year" ? 0 : Math.floor(d.getUTCMonth() / months) * months;
    from = new Date(Date.UTC(d.getUTCFullYear(), startMonth + offset * months, 1));
    to = new Date(Date.UTC(from.getUTCFullYear(), from.getUTCMonth() + months, 0));
  }
  return { from: iso(from), to: iso(to), day: iso(from) };
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A short name for a period: "Dec 2026", "Q4 2026", "2026", "Dec 14 – Dec 20, 2026". */
export function periodLabel(from: string, to: string, grain: Grain): string {
  const f = new Date(`${from}T00:00:00Z`);
  const t = new Date(`${to}T00:00:00Z`);
  const y = f.getUTCFullYear();
  if (grain === "year") return `${y}`;
  if (grain === "quarter") return `Q${Math.floor(f.getUTCMonth() / 3) + 1} ${y}`;
  if (grain === "month") return `${MONTHS[f.getUTCMonth()]} ${y}`;
  return `${MONTHS[f.getUTCMonth()]} ${f.getUTCDate()} – ${MONTHS[t.getUTCMonth()]} ${t.getUTCDate()}, ${t.getUTCFullYear()}`;
}

/**
 * Money in by income category on the left, money out by spending category on the right. What is not spent
 * shows as "Saved"; spending beyond income shows as "From savings" on the left, so both sides add up.
 */
export function categoryFlow(income: CategoryRow[], spending: CategoryRow[], maxIn = 5, maxOut = 8): YearFlow & { saved: number; drawn: number } {
  const ins = slices(income, maxIn);
  const outs = slices(spending, maxOut);
  const inTotal = ins.reduce((n, s) => n + s.cents, 0);
  const outTotal = outs.reduce((n, s) => n + s.cents, 0);
  const saved = Math.max(0, inTotal - outTotal);
  const drawn = Math.max(0, outTotal - inTotal);
  const sources = ins.map((s) => ({ key: `in:${s.category}`, label: s.category, cents: s.cents }));
  if (drawn > 0) sources.push({ key: "drawn", label: "From savings", cents: drawn });
  const sinks = outs.map((s) => ({ key: `out:${s.category}`, label: s.category, cents: s.cents }));
  if (saved > 0) sinks.push({ key: "saved", label: "Saved", cents: saved });
  return { year: 0, age: 0, sources, sinks, total: Math.max(inTotal, outTotal), saved, drawn };
}

export interface MapBox { key: string; label: string; cents: number; x: number; y: number; h: number; labelY: number }
export interface MapRibbon { from: string; to: string; cents: number; path: string }

/**
 * Three columns: sources pour into one middle bar, which pours out to the uses. Every ribbon keeps its order,
 * so none cross. Label rows are pushed apart so small boxes stay readable.
 */
export function threeColumn(f: YearFlow, width: number, height: number, bar = 12, gap = 6, labelGap = 16) {
  const total = Math.max(1, f.total);
  const stack = (nodes: FlowNode[], x: number): MapBox[] => {
    const usable = height - gap * Math.max(0, nodes.length - 1);
    let y = 0;
    return nodes.map((n) => {
      const h = Math.max(2, (n.cents / total) * usable);
      const b = { key: n.key, label: n.label, cents: n.cents, x, y, h, labelY: y + h / 2 };
      y += h + gap;
      return b;
    });
  };
  const spread = (bs: MapBox[]) => {
    let last = -Infinity;
    for (const b of bs) {
      b.labelY = Math.max(b.labelY, last + labelGap);
      last = b.labelY;
    }
    return bs;
  };
  const midX = width / 2 - bar / 2;
  const left = spread(stack(f.sources, 0));
  const right = spread(stack(f.sinks, width - bar));
  const middle: MapBox = { key: "mid", label: "Money in", cents: f.total, x: midX, y: 0, h: height, labelY: height / 2 };
  const curve = (x0: number, a0: number, a1: number, x1: number, b0: number, b1: number) => {
    const m = (x0 + x1) / 2;
    const n = (v: number) => v.toFixed(1);
    return `M${n(x0)},${n(a0)} C${n(m)},${n(a0)} ${n(m)},${n(b0)} ${n(x1)},${n(b0)} L${n(x1)},${n(b1)} C${n(m)},${n(b1)} ${n(m)},${n(a1)} ${n(x0)},${n(a1)} Z`;
  };
  const ribbons: MapRibbon[] = [];
  let at = 0;
  for (const b of left) {
    const h = (b.cents / total) * height;
    ribbons.push({ from: b.key, to: "mid", cents: b.cents, path: curve(b.x + bar, b.y, b.y + b.h, midX, at, at + h) });
    at += h;
  }
  at = 0;
  for (const b of right) {
    const h = (b.cents / total) * height;
    ribbons.push({ from: "mid", to: b.key, cents: b.cents, path: curve(midX + bar, at, at + h, b.x, b.y, b.y + b.h) });
    at += h;
  }
  const bottom = Math.max(height, ...left.map((b) => b.labelY + 8), ...right.map((b) => b.labelY + 8));
  return { left, right, middle, ribbons, bottom };
}
