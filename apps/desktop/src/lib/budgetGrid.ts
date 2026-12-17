// Helpers for the budget grid: which periods to show, what a cell counts as, and group totals.
import type { BudgetGridData, GridRow } from "./api";

export type GridView = "month" | "year" | "decade";

/** What each view asks for: grain, how many periods, and how far the arrows move. */
export const VIEWS: Record<GridView, { grain: "month" | "year"; count: number; step: number; label: string }> = {
  month: { grain: "month", count: 12, step: 1, label: "Month" },
  year: { grain: "year", count: 5, step: 1, label: "Year" },
  decade: { grain: "year", count: 10, step: 10, label: "Decade" },
};

/** The first period of a view, shifted by `offset` steps. Months start two before today; years one before; decades on the decade. */
export function windowStart(today: Date, view: GridView, offset: number): string {
  const y = today.getFullYear();
  const m = today.getMonth();
  if (view === "month") {
    const d = new Date(y, m - 2 + offset, 1);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
  }
  if (view === "year") return String(y - 1 + offset);
  return String(Math.floor(y / 10) * 10 + offset * 10);
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export function periodName(p: string): string {
  if (p.length === 4) return p;
  return `${MONTHS[Number(p.slice(5, 7)) - 1]} ${p.slice(0, 4)}`;
}

/** "2026" or "Oct 2026 – Sep 2027". */
export function rangeTitle(periods: string[]): string {
  if (!periods.length) return "";
  const a = periods[0];
  const b = periods[periods.length - 1];
  if (a.length === 4) return a === b ? a : `${a} – ${b}`;
  return a.slice(0, 4) === b.slice(0, 4) && a.slice(5) === "01" && b.slice(5) === "12" ? a.slice(0, 4) : `${periodName(a)} – ${periodName(b)}`;
}

/** Where a column sits against today: -1 past, 0 the current period, 1 ahead. */
export function when(g: BudgetGridData, i: number, todayKey: string): -1 | 0 | 1 {
  if (g.current >= 0) return i < g.current ? -1 : i === g.current ? 0 : 1;
  const p = g.periods[i] ?? "";
  return p.localeCompare(todayKey.slice(0, p.length)) < 0 ? -1 : 1;
}

/** What a cell counts as in totals: what happened, up to and including now; the plan after. */
export function value(row: GridRow, i: number, w: -1 | 0 | 1): number {
  const c = row.cells[i];
  if (!c) return 0;
  return w === 1 ? c.plannedCents : c.actualCents;
}

export function sum(rows: GridRow[], i: number, w: -1 | 0 | 1): number {
  return rows.reduce((n, r) => n + value(r, i, w), 0);
}

export const GROUPS: { key: GridRow["group"]; label: string }[] = [
  { key: "fixed", label: "Fixed expenses" },
  { key: "flexible", label: "Flexible expenses" },
  { key: "nonMonthly", label: "Non-monthly expenses" },
];

/** "1st", "2nd", "3rd", "4th", "11th", "21st". */
export function ordinal(n: number): string {
  const t = n % 100;
  if (t >= 11 && t <= 13) return `${n}th`;
  return `${n}${["th", "st", "nd", "rd"][n % 10] ?? "th"}`;
}

/** Basic categories shown at $0 before any statement is imported, so the grid shows its shape and can be typed into.
 * The names match the categories Golden's own rules sort transactions into. */
export const STARTER: { category: string; group: GridRow["group"] }[] = [
  { category: "Salary", group: "income" },
  { category: "Other income", group: "income" },
  { category: "Housing", group: "fixed" },
  { category: "Utilities", group: "fixed" },
  { category: "Phone and internet", group: "fixed" },
  { category: "Insurance", group: "fixed" },
  { category: "Subscriptions", group: "fixed" },
  { category: "Groceries", group: "flexible" },
  { category: "Dining out", group: "flexible" },
  { category: "Gas", group: "flexible" },
  { category: "Shopping", group: "flexible" },
  { category: "Health", group: "flexible" },
  { category: "Travel", group: "nonMonthly" },
  { category: "Gifts", group: "nonMonthly" },
];

/** True when nothing has happened yet in any period shown: no statement lines at all. */
export function noActuals(g: BudgetGridData): boolean {
  return g.rows.every((r) => r.cells.every((c) => !c.actualCents));
}

/** Before any statement, add the starter categories the grid lacks, at $0, so the layout is visible.
 * Returns the grid unchanged once anything has actually happened. `starter` names the rows added. */
export function withStarter(g: BudgetGridData): { grid: BudgetGridData; starter: Set<string> } {
  const starter = new Set<string>();
  if (!noActuals(g)) return { grid: g, starter };
  const have = new Set(g.rows.map((r) => r.category));
  const extra: GridRow[] = [];
  for (const s of STARTER) {
    if (have.has(s.category)) continue;
    starter.add(s.category);
    extra.push({ category: s.category, group: s.group, dueDay: null, budgeted: true, cells: g.periods.map(() => ({ actualCents: 0, plannedCents: 0, source: "" })) });
  }
  return { grid: { ...g, rows: [...g.rows, ...extra] }, starter };
}

/** A section's rows with subcategories under their parent: `head` is the parent's own row when
 * it has one in this section, else null (a subtotal line is shown instead). */
export type GridItem = { kind: "row"; row: GridRow; depth: 0 | 1 } | { kind: "parent"; name: string; head: GridRow | null; rows: GridRow[] };

export function nestGrid(rows: GridRow[], parents: Record<string, string>): GridItem[] {
  const top = (c: string) => parents[c] ?? c;
  const order: string[] = [];
  const by = new Map<string, GridRow[]>();
  for (const r of rows) {
    const t = top(r.category);
    if (!by.has(t)) { by.set(t, []); order.push(t); }
    by.get(t)!.push(r);
  }
  const out: GridItem[] = [];
  for (const t of order) {
    const g = by.get(t)!;
    const kids = g.filter((r) => r.category !== t);
    const head = g.find((r) => r.category === t) ?? null;
    if (!kids.length) { out.push({ kind: "row", row: head!, depth: 0 }); continue; }
    out.push({ kind: "parent", name: t, head, rows: g });
    for (const k of kids) out.push({ kind: "row", row: k, depth: 1 });
  }
  return out;
}

/** Column total with each dollar once: actuals add up; a plan on a parent covers its subcategories'
 * plans rather than adding to them. */
export function sumOnce(rows: GridRow[], i: number, w: -1 | 0 | 1, parents: Record<string, string>): number {
  if (w !== 1) return sum(rows, i, w);
  let n = 0;
  for (const it of nestGrid(rows, parents)) {
    if (it.kind === "row") { if (it.depth === 0) n += value(it.row, i, w); continue; }
    const own = it.head ? value(it.head, i, w) : 0;
    n += own > 0 ? own : sum(it.rows.filter((r) => r !== it.head), i, w);
  }
  return n;
}
