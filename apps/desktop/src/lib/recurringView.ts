// Headline tiles and card groups for the Recurring screen (Design 2.0).
import type { Recurring } from "./api";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
import { upcoming } from "./upcoming";
import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

const whole = (c: number) => formatCents(c, { whole: true });
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "Dec 14" from 2026-12-14. */
export function shortDate(day: string): string {
  const [, m, d] = day.split("-").map(Number);
  return m && d ? `${MONTHS[m - 1]} ${d}` : day;
}

/** Bills a year, due in the next 30 days (the dark tile), paychecks a year and what cancelling would save. */
export function recurringTiles(rows: Recurring[], marks: string[], today: string): StatTile[] {
  if (!rows.length) return [];
  const out = rows.filter((r) => r.typicalCents < 0);
  const inc = rows.filter((r) => r.typicalCents > 0);
  const yearlyOut = out.reduce((s, r) => s - r.yearlyCents, 0);
  const soon = upcoming(rows, today, 5).filter((u) => u.cents < 0 && Date.parse(u.date) - Date.parse(today) < 30 * 86_400_000);
  const soonCents = soon.reduce((s, u) => s - u.cents, 0);
  const cancel = out.filter((r) => marks.includes(r.payee));
  const saves = cancel.reduce((s, r) => s - r.yearlyCents, 0);
  return [
    {
      key: "soon", icon: "calendar-dots", inverse: true, value: whole(soonCents), label: "Due in the next 30 days",
      note: soon.length ? `${soon.length} ${soon.length === 1 ? "payment" : "payments"}, next ${soon[0].payee} on ${shortDate(soon[0].date)}` : "Nothing due",
    },
    { key: "out", icon: "repeat", tone: "danger", value: whole(yearlyOut), label: "Bills a year", note: `${out.length} regular ${out.length === 1 ? "payment" : "payments"}, about ${whole(yearlyOut / 12)} a month` },
    { key: "in", icon: "money-wavy", tone: "ok", value: whole(inc.reduce((s, r) => s + r.yearlyCents, 0)), label: "Paychecks a year", note: inc.length ? `${inc.length} regular ${inc.length === 1 ? "deposit" : "deposits"}` : "None found yet" },
    {
      key: "cancel", icon: "scissors", tone: "warn", value: whole(saves), label: "Cancelling would save",
      note: cancel.length ? `${cancel.length} marked to cancel, a year` : "Mark any you don't need", noteTone: cancel.length ? "ok" : undefined,
    },
  ];
}

export type RecurringCard = CardItem & { row: Recurring };

/** Money going out, then money coming in; each soonest first. */
export function recurringGroups(rows: Recurring[], marks: string[]): CardGroup<RecurringCard>[] {
  const card = (r: Recurring): RecurringCard => ({
    key: r.payee, title: r.payee, row: r,
    chip: marks.includes(r.payee) ? { label: "To cancel", tone: "warn" } : undefined,
    details: [r.cadence[0].toUpperCase() + r.cadence.slice(1), `next ${shortDate(r.nextExpected)}`],
    amount: formatCents(r.typicalCents), amountTone: r.typicalCents > 0 ? "ok" : undefined,
    amountNote: `${whole(Math.abs(r.yearlyCents))} a year`,
  });
  const soonest = (a: Recurring, b: Recurring) => a.nextExpected.localeCompare(b.nextExpected) || a.payee.localeCompare(b.payee);
  const out = rows.filter((r) => r.typicalCents < 0).sort(soonest);
  const inc = rows.filter((r) => r.typicalCents >= 0).sort(soonest);
  const groups: CardGroup<RecurringCard>[] = [];
  if (out.length) groups.push({ key: "out", title: "Bills and subscriptions", color: "var(--danger)", total: `${whole(out.reduce((s, r) => s - r.yearlyCents, 0))} a year`, items: out.map(card) });
  if (inc.length) groups.push({ key: "in", title: "Paychecks and income", color: "var(--ok)", total: `${whole(inc.reduce((s, r) => s + r.yearlyCents, 0))} a year`, items: inc.map(card) });
  return groups;
}
