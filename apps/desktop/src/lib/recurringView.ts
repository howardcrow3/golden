// Headline tiles and card groups for the Recurring screen (Design 2.0).
import type { Recurring } from "./api";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
import { upcoming } from "./upcoming";
import type { CardGroup, CardItem } from "../turtlebox/tb-cards";
import { looksLikeTransfer, merchantName } from "./setup/setupData";

const whole = (c: number) => formatCents(c, { whole: true });
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "Dec 14" from 2026-12-14. */
export function shortDate(day: string): string {
  const [, m, d] = day.split("-").map(Number);
  return m && d ? `${MONTHS[m - 1]} ${d}` : day;
}

/** Money moved to another account of yours on a schedule: filed as Transfer, or the bank says so. */
export const isTransfer = (r: Recurring) => r.typicalCents < 0 && (r.category === "Transfer" || looksLikeTransfer(r.payee));
/** Bills and subscriptions: money out on a schedule that isn't a transfer. */
export const isBill = (r: Recurring) => r.typicalCents < 0 && !isTransfer(r);

/** Due in the next 30 days (the dark tile), bills a year, paychecks a year and transfers a year. */
export function recurringTiles(rows: Recurring[], today: string): StatTile[] {
  if (!rows.length) return [];
  const bills = rows.filter(isBill);
  const moves = rows.filter(isTransfer);
  const inc = rows.filter((r) => r.typicalCents > 0);
  const yearlyOut = bills.reduce((s, r) => s - r.yearlyCents, 0);
  const soon = upcoming(bills, today, 5).filter((u) => u.cents < 0 && Date.parse(u.date) - Date.parse(today) < 30 * 86_400_000);
  const soonCents = soon.reduce((s, u) => s - u.cents, 0);
  const moved = moves.reduce((s, r) => s - r.yearlyCents, 0);
  return [
    {
      key: "soon", icon: "calendar-dots", inverse: true, value: whole(soonCents), label: "Due in the next 30 days",
      note: soon.length ? `${soon.length} ${soon.length === 1 ? "payment" : "payments"}, next ${merchantName(soon[0].payee)} on ${shortDate(soon[0].date)}` : "Nothing due",
    },
    { key: "out", icon: "repeat", tone: "danger", value: whole(yearlyOut), label: "Bills a year", note: `${bills.length} regular ${bills.length === 1 ? "payment" : "payments"}, about ${whole(yearlyOut / 12)} a month` },
    { key: "in", icon: "money-wavy", tone: "ok", value: whole(inc.reduce((s, r) => s + r.yearlyCents, 0)), label: "Paychecks a year", note: inc.length ? `${inc.length} regular ${inc.length === 1 ? "deposit" : "deposits"}` : "None found yet" },
    {
      key: "moves", icon: "arrows-left-right", value: whole(moved), label: "Transfers a year",
      note: moves.length ? `${moves.length} regular ${moves.length === 1 ? "move" : "moves"} between your accounts, not spending` : "None found yet",
    },
  ];
}

export type RecurringCard = CardItem & { row: Recurring };

/** Bills, then transfers between your accounts, then money coming in; each soonest first. */
export function recurringGroups(rows: Recurring[]): CardGroup<RecurringCard>[] {
  const card = (r: Recurring): RecurringCard => ({
    key: r.payee, title: merchantName(r.payee), row: r,
    details: [r.cadence[0].toUpperCase() + r.cadence.slice(1), `next ${shortDate(r.nextExpected)}`],
    amount: formatCents(r.typicalCents), amountTone: r.typicalCents > 0 ? "ok" : undefined,
    amountNote: `${whole(Math.abs(r.yearlyCents))} a year`,
  });
  const soonest = (a: Recurring, b: Recurring) => a.nextExpected.localeCompare(b.nextExpected) || a.payee.localeCompare(b.payee);
  const total = (xs: Recurring[]) => `${whole(xs.reduce((s, r) => s + Math.abs(r.yearlyCents), 0))} a year`;
  const bills = rows.filter(isBill).sort(soonest);
  const moves = rows.filter(isTransfer).sort(soonest);
  const inc = rows.filter((r) => r.typicalCents >= 0).sort(soonest);
  const groups: CardGroup<RecurringCard>[] = [];
  if (bills.length) groups.push({ key: "out", title: "Bills and subscriptions", color: "var(--danger)", total: total(bills), items: bills.map(card) });
  if (moves.length) groups.push({ key: "moves", title: "Transfers between your accounts", color: "var(--muted)", total: total(moves), items: moves.map(card) });
  if (inc.length) groups.push({ key: "in", title: "Paychecks and income", color: "var(--ok)", total: total(inc), items: inc.map(card) });
  return groups;
}
