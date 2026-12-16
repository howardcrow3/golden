// The Overview dashboard: every widget Golden offers, and the pure logic for laying them out
// in two columns. The layout is saved in the database (so it is in backups) by dashboardStore.

import type { Page } from "./navTree";

export type Column = 0 | 1;

export interface WidgetChoice { value: string; label: string }
export interface WidgetSetting { key: string; label: string; choices: WidgetChoice[]; default: string }

export interface WidgetDef {
  key: string;
  label: string;
  /** One line for the Customize dashboard list. */
  blurb: string;
  /** The full screen this widget opens. */
  page?: Page;
  column: Column;
  /** Shown on a new dashboard. */
  on: boolean;
  settings?: WidgetSetting[];
}

export const RANGES: WidgetChoice[] = [
  { value: "1m", label: "1 month" },
  { value: "3m", label: "3 months" },
  { value: "6m", label: "6 months" },
  { value: "1y", label: "1 year" },
  { value: "all", label: "All time" },
];

export const WIDGETS: WidgetDef[] = [
  { key: "recap", label: "Weekly recap", blurb: "Last week's spending, bills due and savings found.", column: 0, on: true },
  {
    key: "spending", label: "Spending", blurb: "This month day by day, against last month.", page: "Cash flow", column: 0, on: true,
    settings: [{ key: "compare", label: "Compare with", choices: [{ value: "last", label: "This month vs last month" }, { value: "none", label: "This month only" }], default: "last" }],
  },
  { key: "investments", label: "Investments", blurb: "What you hold, the change, and your largest holdings.", page: "Investments", column: 0, on: true },
  { key: "net-worth", label: "Net worth", blurb: "Net worth over time, with a range to pick.", page: "Net worth", column: 0, on: true, settings: [{ key: "range", label: "Range", choices: RANGES, default: "1y" }] },
  {
    key: "period", label: "Income and spending", blurb: "Income, spending and top categories for a week, month, quarter or year.", page: "Cash flow", column: 0, on: false,
    settings: [{ key: "grain", label: "Period", choices: [{ value: "week", label: "Week" }, { value: "month", label: "Month" }, { value: "quarter", label: "Quarter" }, { value: "year", label: "Year" }], default: "month" }],
  },
  { key: "insights", label: "Insights", blurb: "Unusual spending and changes worth a look.", page: "Suggestions", column: 0, on: false },
  { key: "close", label: "Month close", blurb: "Check last month off once every line is right.", page: "Transactions", column: 0, on: false },
  { key: "balance", label: "Balance sheet", blurb: "What you own and owe today, by kind.", page: "Net worth", column: 0, on: false },
  { key: "budget", label: "Budget", blurb: "Income, expenses and goals against this month's budget.", page: "Budget", column: 1, on: true },
  { key: "goals", label: "Goals", blurb: "Progress toward each goal and whether it is on track.", page: "Goals", column: 1, on: true },
  { key: "recurring", label: "Recurring", blurb: "Bills and subscriptions coming up next.", page: "Recurring", column: 1, on: true },
  { key: "getting-started", label: "Getting started", blurb: "Steps to set Golden up. Hides itself when done.", column: 1, on: true },
  { key: "plan", label: "Retirement plan", blurb: "Your plan in one sentence and anything it is missing.", page: "Retirement", column: 1, on: true },
  { key: "safe", label: "Safe to spend", blurb: "What you can spend before payday and stay on plan.", page: "Budget", column: 1, on: false },
  { key: "next", label: "Next weeks", blurb: "Money in and out over the coming weeks.", page: "Recurring", column: 1, on: false },
  { key: "suggestions", label: "Suggestions", blurb: "Ideas to strengthen your plan.", page: "Suggestions", column: 1, on: false },
];

export interface WidgetPlace { key: string; column: Column; hidden: boolean; settings: Record<string, string> }
export interface DashboardLayout { version: number; widgets: WidgetPlace[] }

export const LAYOUT_VERSION = 1;
const byKey = new Map(WIDGETS.map((w) => [w.key, w]));
export const widgetDef = (key: string): WidgetDef | undefined => byKey.get(key);

export function defaultLayout(): DashboardLayout {
  return { version: LAYOUT_VERSION, widgets: WIDGETS.map((w) => ({ key: w.key, column: w.column, hidden: !w.on, settings: {} })) };
}

/** A saved layout made whole: unknown widgets and settings dropped, new widgets added in their
 *  default column (shown if they are on by default), duplicates kept once. */
export function normalize(saved: Partial<DashboardLayout> | null | undefined): DashboardLayout {
  const raw = Array.isArray(saved?.widgets) ? saved!.widgets : [];
  if (!raw.length) return defaultLayout();
  const seen = new Set<string>();
  const widgets: WidgetPlace[] = [];
  for (const w of raw) {
    const def = w && typeof w.key === "string" ? byKey.get(w.key) : undefined;
    if (!def || seen.has(def.key)) continue;
    seen.add(def.key);
    const settings: Record<string, string> = {};
    for (const s of def.settings ?? []) {
      const v = w.settings?.[s.key];
      if (typeof v === "string" && s.choices.some((c) => c.value === v)) settings[s.key] = v;
    }
    widgets.push({ key: def.key, column: w.column === 1 ? 1 : 0, hidden: !!w.hidden, settings });
  }
  for (const def of WIDGETS) if (!seen.has(def.key)) widgets.push({ key: def.key, column: def.column, hidden: !def.on, settings: {} });
  return { version: LAYOUT_VERSION, widgets };
}

/** The widgets of one column in order; `all` includes hidden ones (for the Customize list). */
export function columnOf(l: DashboardLayout, column: Column, all = false): WidgetPlace[] {
  return l.widgets.filter((w) => w.column === column && (all || !w.hidden));
}

/** Move a widget to position `index` of `column` (index counts that column's widgets, hidden ones too). */
export function moveTo(l: DashboardLayout, key: string, column: Column, index: number): DashboardLayout {
  const it = l.widgets.find((w) => w.key === key);
  if (!it) return l;
  const rest = l.widgets.filter((w) => w.key !== key);
  const moved = { ...it, column };
  const col = rest.filter((w) => w.column === column);
  const i = Math.max(0, Math.min(index, col.length));
  let at: number;
  if (i < col.length) at = rest.indexOf(col[i]);
  else at = col.length ? rest.indexOf(col[col.length - 1]) + 1 : rest.length;
  const widgets = [...rest.slice(0, at), moved, ...rest.slice(at)];
  if (widgets.every((w, n) => w === l.widgets[n] || (w.key === l.widgets[n]?.key && w.column === l.widgets[n]?.column))) return l;
  return { ...l, widgets };
}

/** Move a widget one step: up/down in its column, or across to the other column at the same height. */
export function nudge(l: DashboardLayout, key: string, dir: "up" | "down" | "left" | "right"): DashboardLayout {
  const it = l.widgets.find((w) => w.key === key);
  if (!it) return l;
  const col = columnOf(l, it.column, true);
  const i = col.findIndex((w) => w.key === key);
  if (dir === "up") return i > 0 ? moveTo(l, key, it.column, i - 1) : l;
  if (dir === "down") return i < col.length - 1 ? moveTo(l, key, it.column, i + 1) : l;
  const to: Column = dir === "left" ? 0 : 1;
  return to === it.column ? l : moveTo(l, key, to, i);
}

export function setShown(l: DashboardLayout, key: string, shown: boolean): DashboardLayout {
  return { ...l, widgets: l.widgets.map((w) => (w.key === key ? { ...w, hidden: !shown } : w)) };
}

export function setting(l: DashboardLayout, key: string, name: string): string {
  const def = byKey.get(key)?.settings?.find((s) => s.key === name);
  const v = l.widgets.find((w) => w.key === key)?.settings[name];
  return v ?? def?.default ?? "";
}

export function setSetting(l: DashboardLayout, key: string, name: string, value: string): DashboardLayout {
  const def = byKey.get(key)?.settings?.find((s) => s.key === name);
  if (!def || !def.choices.some((c) => c.value === value)) return l;
  return { ...l, widgets: l.widgets.map((w) => (w.key === key ? { ...w, settings: { ...w.settings, [name]: value } } : w)) };
}

/** The layout kept by the old "Choose and order cards" list (on this computer only). */
export function fromOldLayout(old: { order?: unknown; hidden?: unknown } | null): DashboardLayout | null {
  if (!old || !Array.isArray(old.order)) return null;
  const hidden = new Set(Array.isArray(old.hidden) ? old.hidden : []);
  const l = defaultLayout();
  // The old cards were one column; keep their order and on/off, and put the rest after.
  const oldKeys = (old.order as unknown[]).filter((k): k is string => typeof k === "string" && byKey.has(k));
  const widgets = [
    ...oldKeys.map((k) => ({ ...l.widgets.find((w) => w.key === k)!, hidden: hidden.has(k) })),
    ...l.widgets.filter((w) => !oldKeys.includes(w.key)),
  ];
  return { ...l, widgets };
}
