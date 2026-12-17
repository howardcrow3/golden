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

export function percentOf(g: GoalRow): number {
  return g.percentRaw ?? g.percent;
}

/** Bar tone: the chip's, or the accent when there's nothing to judge by. */
export function barTone(g: GoalRow): Tone {
  return STATUS[g.status].tone;
}

const ex = (r: Partial<GoalRow> & Pick<GoalRow, "name" | "targetCents" | "savedCents" | "byDate" | "status">): GoalRow => ({
  kind: "save",
  image: "",
  monthsLeft: 0,
  monthlyNeededCents: 0,
  percent: Math.min(100, Math.floor((r.savedCents * 100) / r.targetCents)),
  percentRaw: Math.floor((r.savedCents * 100) / r.targetCents),
  typicalMonthlyCents: null,
  spendingReduces: true,
  ...r,
});

/** Example save-up goals shown before any are set, so the screen shows how it works. Dates are
 *  set relative to `today` so they always read sensibly. */
export function exampleGoals(today: Date): GoalRow[] {
  const y = today.getUTCFullYear();
  const m = today.getUTCMonth() + 1;
  const at = (ahead: number) => {
    const i = y * 12 + m - 1 + ahead;
    return `${Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, "0")}`;
  };
  return [
    ex({ name: "Emergency fund", image: "umbrella", targetCents: 2_000_000, savedCents: 450_000, byDate: `${at(13)}-01`, status: "ahead", monthsAhead: 4, projected: at(9), monthlyCents: 175_000 }),
    ex({ name: "Summer trip", image: "trip", targetCents: 500_000, savedCents: 236_000, byDate: `${at(6)}-01`, status: "behind", monthsAhead: -2, projected: at(8), monthlyCents: 33_000 }),
    ex({ name: "Next car", image: "car", targetCents: 1_000_000, savedCents: 500_000, byDate: "", status: "no_date", projected: at(20), monthlyCents: 25_000 }),
    ex({ name: "Kitchen redo", image: "tools", targetCents: 1_200_000, savedCents: 1_260_000, byDate: `${at(-1)}-01`, status: "done" }),
  ];
}
