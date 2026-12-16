// Life map: a life laid out in years, months or weeks, coloured by chapter, with the plan's milestones marked.
import type { Milestone } from "./api";

export type LifeUnit = "years" | "months" | "weeks";
export interface Chapter {
  name: string;
  /** Age at which the chapter starts. */
  start: number;
}

/** Age used when nobody's birth date is known, so the map still draws. */
export const ASSUMED_AGE = 40;
const STORE = "golden.lifeChapters";

/** Chapters drawn until the person makes their own: growing up, working years and retirement. */
export function defaultChapters(retireAge: number): Chapter[] {
  const r = Math.max(23, Math.round(retireAge || 67));
  return [
    { name: "Growing up", start: 0 },
    { name: "Working years", start: 22 },
    { name: "Retirement", start: r },
  ];
}

/** Chapters sorted by start age, with blank names and duplicate starts dropped. */
export function tidy(list: Chapter[]): Chapter[] {
  const seen = new Set<number>();
  return list
    .map((c) => ({ name: c.name.trim(), start: Math.max(0, Math.min(120, Math.round(Number(c.start) || 0))) }))
    .filter((c) => c.name && !seen.has(c.start) && (seen.add(c.start), true))
    .sort((a, b) => a.start - b.start);
}

export function loadChapters(store: Pick<Storage, "getItem"> | undefined = globalThis.localStorage): Chapter[] | null {
  try {
    const raw = store?.getItem(STORE);
    if (!raw) return null;
    const list = JSON.parse(raw);
    return Array.isArray(list) ? tidy(list) : null;
  } catch {
    return null;
  }
}

export function saveChapters(list: Chapter[] | null, store: Pick<Storage, "setItem" | "removeItem"> | undefined = globalThis.localStorage): void {
  try {
    if (list) store?.setItem(STORE, JSON.stringify(tidy(list)));
    else store?.removeItem(STORE);
  } catch {
    /* not kept, still drawn */
  }
}

/** Index of the chapter an age falls in, or -1 before the first chapter. */
export function chapterAt(chapters: Chapter[], age: number): number {
  let k = -1;
  chapters.forEach((c, i) => { if (c.start <= age) k = i; });
  return k;
}

/** Birth date to use: the person's own, or one that makes them ASSUMED_AGE today. */
export function birthOrAssumed(birthDate: string | undefined, today: Date): { birth: Date; assumed: boolean } {
  const d = birthDate ? new Date(`${birthDate}T00:00:00`) : null;
  if (d && !Number.isNaN(d.getTime()) && d <= today) return { birth: d, assumed: false };
  return { birth: new Date(today.getFullYear() - ASSUMED_AGE, today.getMonth(), today.getDate()), assumed: true };
}

export const perRow = (u: LifeUnit) => (u === "weeks" ? 52 : u === "months" ? 12 : 10);

export interface LifeCell {
  /** Age in whole years at the start of the cell. */
  age: number;
  /** Position in the grid. */
  row: number;
  col: number;
  past: boolean;
  chapter: number;
  label: string;
}

/**
 * Cells from birth to `endAge`. Weeks and months: one row per year of age. Years: ten to a row.
 * A cell is past once its start is before today.
 */
export function lifeCells(birth: Date, endAge: number, unit: LifeUnit, today: Date, chapters: Chapter[]): LifeCell[] {
  const out: LifeCell[] = [];
  const last = Math.max(0, Math.min(120, Math.round(endAge)));
  const by = birth.getFullYear();
  for (let age = 0; age <= last; age++) {
    const yearStart = new Date(by + age, birth.getMonth(), birth.getDate());
    const n = unit === "years" ? 1 : perRow(unit);
    for (let k = 0; k < n; k++) {
      const start = unit === "months" ? new Date(by + age, birth.getMonth() + k, 1) : unit === "weeks" ? new Date(yearStart.getTime() + k * 7 * 86_400_000) : yearStart;
      const row = unit === "years" ? Math.floor(age / 10) : age;
      const col = unit === "years" ? age % 10 : k;
      const when = unit === "years" ? `${by + age}` : unit === "months" ? start.toLocaleDateString("en-US", { month: "short", year: "numeric" }) : `week ${k + 1} of age ${age}`;
      out.push({ age, row, col, past: start < today, chapter: chapterAt(chapters, age), label: `Age ${age} · ${when}` });
    }
  }
  return out;
}

/** Milestones placed on the map by calendar year (so they land right on a partner's map too). */
export function milestoneSpots(milestones: Milestone[], cells: LifeCell[], birthYear: number): { m: Milestone; cell: LifeCell }[] {
  return milestones
    .map((m) => ({ m, cell: cells.find((c) => c.age === m.year - birthYear) }))
    .filter((x): x is { m: Milestone; cell: LifeCell } => !!x.cell);
}

/** Years each chapter covers within the map, for the legend. */
export function chapterSpans(chapters: Chapter[], endAge: number): { name: string; from: number; to: number; years: number }[] {
  return chapters.map((c, i) => {
    const to = i + 1 < chapters.length ? chapters[i + 1].start - 1 : endAge;
    return { name: c.name, from: c.start, to, years: Math.max(0, to - c.start + 1) };
  }).filter((s) => s.from <= endAge);
}
