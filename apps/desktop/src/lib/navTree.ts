// The sidebar: top-level screens and folding sections of screens. Open sections are kept on this computer.

export const PAGES = [
  "Set up Golden",
  "Overview",
  "Net worth",
  "All accounts",
  "Transactions",
  "Cash flow",
  "Budget",
  "Categories",
  "Recurring",
  "Investments",
  "Loans",
  "Reports",
  "Retirement",
  "What if",
  "Surviving partner",
  "Simulated futures",
  "Plan vs actual",
  "Tax estimate",
  "Explore",
  "Goals",
  "Suggestions",
  "Estate documents",
  "Documents",
  "Banks",
  "Ask",
] as const;

export type Page = (typeof PAGES)[number];

/** A screen in the sidebar. `tab` opens that tab of a screen that has tabs. */
export interface NavItem { label: string; page: Page; tab?: string }
/** A top-level screen, or a section that folds open to show its screens. */
export type NavEntry = { kind: "page"; item: NavItem } | { kind: "section"; key: string; label: string; items: NavItem[] };

const page = (p: Page): NavEntry => ({ kind: "page", item: { label: p, page: p } });

export const NAV: NavEntry[] = [
  // Shown while setup is under way (SideNav hides it once setup is done).
  page("Set up Golden"),
  page("Overview"),
  {
    kind: "section",
    key: "money",
    label: "Money",
    items: [
      { label: "Net worth", page: "Net worth" },
      { label: "All accounts", page: "All accounts" },
      { label: "Transactions", page: "Transactions" },
      { label: "Cash flow", page: "Cash flow" },
      { label: "Budget", page: "Budget" },
      { label: "Categories", page: "Categories" },
      { label: "Recurring", page: "Recurring" },
      { label: "Investments", page: "Investments" },
      { label: "Loans", page: "Loans" },
    ],
  },
  {
    kind: "section",
    key: "reports",
    label: "Reports",
    items: [
      { label: "Spending", page: "Reports", tab: "spending" },
      { label: "Income", page: "Reports", tab: "income" },
      { label: "Cash flow map", page: "Reports", tab: "map" },
      { label: "Estate", page: "Reports", tab: "estate" },
    ],
  },
  {
    kind: "section",
    key: "plan",
    label: "Plan",
    items: [
      { label: "Retirement", page: "Retirement" },
      { label: "What if", page: "What if" },
      { label: "Surviving partner", page: "Surviving partner" },
      { label: "Simulated futures", page: "Simulated futures" },
      { label: "Plan vs actual", page: "Plan vs actual" },
      { label: "Tax estimate", page: "Tax estimate" },
      { label: "Charts", page: "Explore", tab: "charts" },
      { label: "A year in detail", page: "Explore", tab: "year" },
      { label: "Life map", page: "Explore", tab: "life" },
      { label: "Income by tax rate", page: "Explore", tab: "tax" },
      { label: "Compare tax strategies", page: "Explore", tab: "strategies" },
      { label: "Goals", page: "Goals" },
      { label: "Suggestions", page: "Suggestions" },
      { label: "Estate documents", page: "Estate documents" },
    ],
  },
  {
    kind: "section",
    key: "files",
    label: "Files",
    items: [
      { label: "Documents", page: "Documents" },
      { label: "Banks", page: "Banks" },
    ],
  },
  page("Ask"),
];

export function isPage(p: string): p is Page {
  return (PAGES as readonly string[]).includes(p);
}

/** The section that holds a screen, if any. */
export function sectionOf(p: Page, nav: NavEntry[] = NAV): string | null {
  for (const e of nav) if (e.kind === "section" && e.items.some((i) => i.page === p)) return e.key;
  return null;
}

/** Whether a sidebar item is the one showing. A tabbed item matches its tab; an untabbed one matches its screen. */
export function isCurrent(i: NavItem, p: Page, tab: string): boolean {
  if (i.page !== p) return false;
  return i.tab === undefined || i.tab === tab;
}

/** The tab a screen opens on when nothing names one: its first tabbed sidebar item, or none. */
export function defaultTab(p: Page, nav: NavEntry[] = NAV): string {
  for (const e of nav) {
    const items = e.kind === "page" ? [e.item] : e.items;
    const hit = items.find((i) => i.page === p && i.tab !== undefined);
    if (hit) return hit.tab!;
  }
  return "";
}

const KEY = "golden.nav.closed";

/** Sections the person folded shut. All sections start open. */
export function loadClosed(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export function saveClosed(closed: string[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(closed));
  } catch {
    /* not remembered, still applied */
  }
}

export function toggleSection(closed: string[], key: string): string[] {
  return closed.includes(key) ? closed.filter((k) => k !== key) : [...closed, key];
}
