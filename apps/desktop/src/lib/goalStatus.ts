// Words, tones and example goals for the Goals screen and its Overview card.
import type { GoalRow, GoalStatus } from "./api";

export type Tone = "ok" | "warn" | "danger" | "neutral";

export const STATUS: Record<GoalStatus, { label: string; tone: Tone }> = {
  done: { label: "Reached", tone: "ok" },
  ahead: { label: "Ahead", tone: "ok" },
  on_track: { label: "On track", tone: "ok" },
  behind: { label: "At risk", tone: "warn" },
  past_due: { label: "Past its date", tone: "danger" },
  no_date: { label: "", tone: "neutral" },
  unknown: { label: "", tone: "neutral" },
};

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "Jan 2028" from YYYY-MM or YYYY-MM-DD. */
export function monthYear(d: string | null | undefined): string {
  if (!d || !/^\d{4}-\d{2}/.test(d)) return "";
  return `${MONTHS[Number(d.slice(5, 7)) - 1]} ${d.slice(0, 4)}`;
}

function months(n: number): string {
  return `${n} month${n === 1 ? "" : "s"}`;
}

/** The muted words after the chip: "Jan 2028 · 13 months ahead", "No target date · done by Apr 2027". */
export function goalMeta(g: GoalRow): string {
  const by = monthYear(g.byDate);
  if (!by) {
    const when = monthYear(g.projected);
    if (g.status === "done") return "No target date";
    return when ? `No target date · on pace for ${when}` : "No target date";
  }
  if (g.status === "done") return by;
  const a = g.monthsAhead;
  if (a == null) return g.status === "unknown" ? `${by} · import a few months to see your pace` : by;
  if (a > 0) return `${by} (${months(a)} ahead)`;
  if (a < 0) return `${by} (${months(-a)} behind)`;
  return by;
}

const LONG = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** "January 2028" from YYYY-MM or YYYY-MM-DD. */
export function longMonthYear(d: string | null | undefined): string {
  if (!d || !/^\d{4}-\d{2}/.test(d)) return "";
  return `${LONG[Number(d.slice(5, 7)) - 1]} ${d.slice(0, 4)}`;
}

/** "2 years 8 months from now" between two YYYY-MM months; "" when not ahead. */
export function howLong(from: string, to: string | null | undefined): string {
  if (!to || !/^\d{4}-\d{2}/.test(from) || !/^\d{4}-\d{2}/.test(to)) return "";
  const n = (Number(to.slice(0, 4)) - Number(from.slice(0, 4))) * 12 + Number(to.slice(5, 7)) - Number(from.slice(5, 7));
  if (n <= 0) return "";
  const y = Math.floor(n / 12);
  const m = n % 12;
  const part = (k: number, w: string) => `${k} ${w}${k === 1 ? "" : "s"}`;
  return [y ? part(y, "year") : "", m ? part(m, "month") : ""].filter(Boolean).join(" ") + " from now";
}

/** The chip on a goal's card: words and a card-list tone. On track reads in the accent so
 *  "Ahead" (green) stands apart from it. */
export function goalChip(g: GoalRow): { label: string; tone: "ok" | "accent" | "warn" | "danger" | "neutral" } | undefined {
  if (g.status === "done") return { label: "Reached", tone: "ok" };
  if (g.status === "on_track") return { label: "On track", tone: "accent" };
  if (g.status === "no_date") return { label: "No date", tone: "neutral" };
  const s = STATUS[g.status];
  return s.label ? { label: s.label, tone: s.tone === "neutral" ? "neutral" : s.tone } : undefined;
}

export function percentOf(g: GoalRow): number {
  return g.percentRaw ?? g.percent;
}

/** Bar tone: the chip's, or the accent when there's nothing to judge by. */
export function barTone(g: GoalRow): Tone {
  return STATUS[g.status].tone;
}

/** Starting points offered on an empty Goals screen: a name and a picture only. They carry no
 *  amounts or dates, so nothing on the screen can be mistaken for the person's own figures;
 *  opening one starts a new goal with just the name and picture filled in. */
export const GOAL_IDEAS: ReadonlyArray<{ name: string; image: string }> = [
  { name: "Emergency fund", image: "umbrella" },
  { name: "Trip", image: "trip" },
  { name: "Next car", image: "car" },
  { name: "Home project", image: "tools" },
];

/** A blank new goal from an idea: name and picture, every amount zero, no date. */
export function goalFromIdea(idea: { name: string; image: string }): GoalRow {
  return {
    kind: "save",
    name: idea.name,
    image: idea.image,
    targetCents: 0,
    savedCents: 0,
    byDate: "",
    status: "unknown",
    monthsLeft: 0,
    monthlyNeededCents: 0,
    percent: 0,
    percentRaw: 0,
    typicalMonthlyCents: null,
    spendingReduces: true,
  } as GoalRow;
}
