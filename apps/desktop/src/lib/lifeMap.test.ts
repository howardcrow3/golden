import { describe, expect, it } from "vitest";
import { birthOrAssumed, chapterAt, chapterSpans, defaultChapters, lifeCells, loadChapters, milestoneSpots, saveChapters, tidy } from "./lifeMap";

const today = new Date(2026, 11, 16);

describe("lifeMap", () => {
  it("starts with growing up, working years and retirement at the plan's age", () => {
    expect(defaultChapters(62).map((c) => [c.name, c.start])).toEqual([["Growing up", 0], ["Working years", 22], ["Retirement", 62]]);
    expect(defaultChapters(0)[2].start).toBe(67);
  });

  it("tidies chapters: sorted, trimmed, no blanks or repeated starts", () => {
    expect(tidy([{ name: " B ", start: 30 }, { name: "A", start: 10 }, { name: "", start: 5 }, { name: "C", start: 30 }])).toEqual([{ name: "A", start: 10 }, { name: "B", start: 30 }]);
  });

  it("finds the chapter an age falls in", () => {
    const ch = defaultChapters(65);
    expect(chapterAt(ch, 10)).toBe(0);
    expect(chapterAt(ch, 22)).toBe(1);
    expect(chapterAt(ch, 90)).toBe(2);
    expect(chapterAt([{ name: "Later", start: 5 }], 2)).toBe(-1);
  });

  it("assumes age 40 when there is no birth date", () => {
    expect(birthOrAssumed(undefined, today)).toEqual({ birth: new Date(1986, 11, 16), assumed: true });
    expect(birthOrAssumed("1970-03-02", today).assumed).toBe(false);
    expect(birthOrAssumed("2099-01-01", today).assumed).toBe(true);
  });

  it("lays out years ten to a row and marks the years already lived", () => {
    const cells = lifeCells(new Date(1966, 5, 1), 95, "years", today, defaultChapters(65));
    expect(cells).toHaveLength(96);
    expect(cells[35]).toMatchObject({ age: 35, row: 3, col: 5, past: true, chapter: 1 });
    expect(cells[61].past).toBe(false);
    expect(cells[70].chapter).toBe(2);
  });

  it("uses a row per year for months and weeks", () => {
    const m = lifeCells(new Date(2000, 0, 1), 2, "months", today, defaultChapters(65));
    expect(m).toHaveLength(36);
    expect(m[13]).toMatchObject({ age: 1, row: 1, col: 1 });
    expect(lifeCells(new Date(2000, 0, 1), 1, "weeks", today, defaultChapters(65))).toHaveLength(104);
  });

  it("places milestones by calendar year, so a partner's map lines up", () => {
    const cells = lifeCells(new Date(1968, 0, 1), 95, "years", today, defaultChapters(65));
    const spots = milestoneSpots([{ key: "retire", label: "Work ends", year: 2031, age: 65 }], cells, 1968);
    expect(spots[0].cell.age).toBe(63);
  });

  it("measures how long each chapter lasts", () => {
    expect(chapterSpans(defaultChapters(65), 95)).toEqual([
      { name: "Growing up", from: 0, to: 21, years: 22 },
      { name: "Working years", from: 22, to: 64, years: 43 },
      { name: "Retirement", from: 65, to: 95, years: 31 },
    ]);
  });

  it("keeps chapters on this computer and forgets them on reset", () => {
    const m = new Map<string, string>();
    const s = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k) };
    expect(loadChapters(s)).toBeNull();
    saveChapters([{ name: "Abroad", start: 30 }], s);
    expect(loadChapters(s)).toEqual([{ name: "Abroad", start: 30 }]);
    saveChapters(null, s);
    expect(loadChapters(s)).toBeNull();
  });
});
