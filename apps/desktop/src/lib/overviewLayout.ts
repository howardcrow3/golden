// Which Overview cards show and in what order; kept on this computer.

export const CARDS: { key: string; label: string }[] = [
  { key: "recap", label: "Monday recap" },
  { key: "insights", label: "Insights" },
  { key: "close", label: "Month close" },
  { key: "balance", label: "Net worth" },
  { key: "safe", label: "Safe to spend" },
  { key: "next", label: "Next weeks" },
  { key: "bills", label: "Bills calendar" },
  { key: "recurring", label: "Recurring" },
  { key: "watch", label: "Watch lists" },
  { key: "goals", label: "Goals" },
  { key: "debts", label: "Debts" },
  { key: "offset", label: "Mortgage offset" },
  { key: "equity", label: "Equity" },
  { key: "forecast", label: "Forecast" },
  { key: "budgets", label: "Budgets" },
  { key: "cashflow", label: "Cash flow" },
];

export interface Layout { order: string[]; hidden: string[] }

const KEY = "golden.overview.layout";

/** A saved layout, with cards added since it was saved placed at the end. */
export function loadLayout(): Layout {
  let saved: Partial<Layout> = {};
  try {
    saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    saved = {};
  }
  const known = new Set(CARDS.map((c) => c.key));
  const order = (Array.isArray(saved.order) ? saved.order : []).filter((k) => known.has(k));
  for (const c of CARDS) if (!order.includes(c.key)) order.push(c.key);
  const hidden = (Array.isArray(saved.hidden) ? saved.hidden : []).filter((k) => known.has(k));
  return { order, hidden };
}

export function saveLayout(l: Layout): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(l));
  } catch {
    /* ignore */
  }
}

/** Move a card one place up (-1) or down (+1). */
export function move(l: Layout, key: string, by: -1 | 1): Layout {
  const order = [...l.order];
  const i = order.indexOf(key);
  const j = i + by;
  if (i < 0 || j < 0 || j >= order.length) return l;
  [order[i], order[j]] = [order[j], order[i]];
  return { ...l, order };
}

export function toggle(l: Layout, key: string): Layout {
  return { ...l, hidden: l.hidden.includes(key) ? l.hidden.filter((k) => k !== key) : [...l.hidden, key] };
}
