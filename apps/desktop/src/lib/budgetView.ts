// Headline tiles and card groups for Budget's limits (Design 2.0).
import type { BudgetRow } from "./api";
import { nestRows, onceEach, type Parents } from "./categoryTree";
import type { Grain } from "./grain";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
import { daysLeftInMonth, safeToSpend } from "./spendToday";
import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

const whole = (c: number) => formatCents(c, { whole: true });
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** The overall budget: the Total row when there is one, otherwise the categories added up once each. */
export function overall(rows: BudgetRow[], parents: Parents): { budgetCents: number; spentCents: number; remainingCents: number } | null {
  const total = rows.find((r) => r.category === "Total");
  if (total) return total;
  const cats = onceEach(rows.filter((r) => r.category !== "Total"), parents);
  if (!cats.length) return null;
  const budgetCents = cats.reduce((s, r) => s + r.budgetCents, 0);
  const spentCents = cats.reduce((s, r) => s + r.spentCents, 0);
  return { budgetCents, spentCents, remainingCents: cats.reduce((s, r) => s + r.remainingCents, 0) };
}

/** Left to spend (the dark tile), budgeted, spent so far and how many categories are over. */
export function budgetTiles(rows: BudgetRow[], parents: Parents, grain: Grain, today: string, incomeCents: number | null): StatTile[] {
  const all = overall(rows, parents);
  if (!all || all.budgetCents <= 0) return [];
  const over = rows.filter((r) => r.category !== "Total" && r.budgetCents > 0 && r.remainingCents < 0);
  const usedPct = Math.round((all.spentCents / all.budgetCents) * 100);
  const tiles: StatTile[] = [];
  if (grain === "month") {
    const safe = safeToSpend(all.remainingCents, 0, today);
    const month = MONTHS[Number(today.slice(5, 7)) - 1];
    tiles.push({
      key: "left", icon: "wallet", inverse: true, value: safe.over ? whole(-safe.leftCents) : `${whole(safe.perDayCents)} a day`,
      label: safe.over ? `Over budget in ${month}` : "Left to spend",
      note: safe.over ? "more than the whole month's budget" : `for the ${safe.daysLeft} ${safe.daysLeft === 1 ? "day" : "days"} left in ${month}`,
    });
  } else {
    tiles.push({
      key: "left", icon: "wallet", inverse: true, value: whole(Math.abs(all.remainingCents)),
      label: all.remainingCents < 0 ? `Over budget this ${grain}` : `Left this ${grain}`, note: `of ${whole(all.budgetCents)} budgeted`,
    });
  }
  tiles.push({
    key: "budgeted", icon: "calculator", tone: "info", value: whole(all.budgetCents), label: "Budgeted",
    note: incomeCents !== null && grain === "month" ? `${whole(incomeCents)} income expected` : `this ${grain}`,
  });
  let pace: string = `${usedPct}% of the budget`;
  let paceTone: StatTile["noteTone"] = usedPct > 100 ? "danger" : undefined;
  if (grain === "month") {
    const [y, m] = today.split("-").map(Number);
    const days = new Date(Date.UTC(y, m, 0)).getUTCDate();
    const gone = Math.round(((days - daysLeftInMonth(today) + 1) / days) * 100);
    pace = `${usedPct}% with ${gone}% of the month gone`;
    if (usedPct > gone) paceTone = usedPct > 100 ? "danger" : "warn";
  }
  tiles.push({ key: "spent", icon: "shopping-bag", tone: "accent", value: whole(all.spentCents), label: "Spent so far", note: pace, noteTone: paceTone });
  tiles.push({
    key: "over", icon: "warning-circle", tone: over.length ? "danger" : "ok", value: String(over.length), label: over.length === 1 ? "Category over budget" : "Categories over budget",
    note: over.length ? over.slice(0, 3).map((r) => r.category).join(", ") + (over.length > 3 ? ` and ${over.length - 3} more` : "") : "All within their limits",
    noteTone: over.length ? "danger" : "ok",
  });
  return tiles;
}

export type BudgetCard = CardItem & { row: BudgetRow };

function card(r: BudgetRow, grain: Grain): BudgetCard {
  const isOver = r.budgetCents > 0 && r.remainingCents < 0;
  const rolled = r.rolloverCents ?? 0;
  return {
    key: r.category, title: r.category, row: r,
    chip: isOver ? { label: "Over", tone: "danger" } : undefined,
    details: rolled !== 0 ? [`includes ${whole(rolled)} rolled over`] : [],
    amount: `${whole(r.spentCents)} of ${whole(r.budgetCents)}`,
    amountTone: isOver ? "danger" : undefined,
    amountNote: isOver ? `${whole(-r.remainingCents)} over` : `${whole(r.remainingCents)} left`,
    progress: r.budgetCents > 0 ? { value: r.spentCents / r.budgetCents, tone: isOver ? "danger" : "accent" } : { value: 0 },
    muted: r.budgetCents <= 0 && r.spentCents === 0,
  };
}

/**
 * One group per parent category with subcategories (its header is the parent's own budget), then
 * one group for the categories that stand alone. The Total row is left out: it is the tiles.
 */
export function budgetGroups(rows: BudgetRow[], parents: Parents, grain: Grain): CardGroup<BudgetCard>[] {
  const nested = nestRows(rows.filter((r) => r.category !== "Total"), parents);
  const groups: CardGroup<BudgetCard>[] = [];
  const loose: BudgetCard[] = [];
  for (let i = 0; i < nested.length; i++) {
    const r = nested[i];
    if (r.depth !== 0) continue;
    const kids = [];
    for (let j = i + 1; j < nested.length && nested[j].depth === 1; j++) kids.push(nested[j]);
    if (!kids.length) {
      loose.push(card(r, grain));
      continue;
    }
    const isOver = r.budgetCents > 0 && r.remainingCents < 0;
    groups.push({
      key: `p:${r.category}`, title: r.category,
      note: r.budgetCents > 0 ? (isOver ? `${whole(-r.remainingCents)} over` : `${whole(r.remainingCents)} left`) : "no budget of its own",
      noteTone: isOver ? "danger" : undefined,
      total: r.budgetCents > 0 ? `${whole(r.spentCents)} of ${whole(r.budgetCents)}` : whole(r.spentCents),
      progress: r.budgetCents > 0 ? { value: r.spentCents / r.budgetCents, tone: isOver ? "danger" : "accent" } : undefined,
      items: kids.map((k) => card(k, grain)),
    });
  }
  if (loose.length) groups.push({ key: "loose", title: groups.length ? "Other categories" : "Categories", items: loose });
  return groups;
}
