import { describe, expect, it } from "vitest";
import { describeChange, describeSchedule, isFlat, parsePercent, PRESETS, scheduleAmounts } from "./changeOverTime";

describe("scheduleAmounts", () => {
  it("matches the engine: growth from year two, a limit, then a step and a new rate", () => {
    const a = scheduleAmounts(10_000_000, { growthBp: 1000, limitCents: 11_500_000 }, 2027, 2030);
    expect(a.map((x) => x.cents)).toEqual([10_000_000, 11_000_000, 11_500_000, 11_500_000]);
    const b = scheduleAmounts(8_000_000, { changes: [{ year: 2030, stepBp: -2500, growthBp: -200 }, { year: 2028, setCents: 9_000_000 }] }, 2027, 2031);
    expect(b.map((x) => x.cents)).toEqual([8_000_000, 9_000_000, 9_000_000, 6_750_000, 6_615_000]);
  });

  it("never goes below zero and is empty for a backwards range", () => {
    expect(scheduleAmounts(100, { changes: [{ year: 2028, stepBp: -20_000 }] }, 2027, 2028)[1].cents).toBe(0);
    expect(scheduleAmounts(100, {}, 2030, 2029)).toEqual([]);
  });
});

describe("words", () => {
  it("describes the default and a change", () => {
    expect(isFlat({})).toBe(true);
    expect(describeSchedule({})).toBe("Keeps pace with inflation");
    expect(describeSchedule({ growthBp: 200, limitCents: 20_000_000, changes: [{ year: 2030, stepBp: 1000 }] })).toBe("Grows 2% a year above inflation, up to $200,000, 1 change (2030)");
    expect(describeChange({ year: 2035, setCents: 7_000_000, growthBp: -100 })).toBe("2035: becomes $70,000 a year, then falls 1% a year");
  });

  it("parses percentages people type", () => {
    expect(parsePercent("+10%", "x", -100, 100)).toBe(1000);
    expect(parsePercent("-2.5", "x", -50, 50)).toBe(-250);
    expect(parsePercent("  ", "x", 0, 1)).toBeNull();
    expect(() => parsePercent("99", "Rate", -50, 50)).toThrow("Rate: enter a percentage from -50 to 50.");
  });

  it("every preset makes a schedule the engine accepts", () => {
    for (const p of PRESETS) {
      const s = p.make(2027, 10_000_000);
      for (const c of s.changes ?? []) expect(c.setCents != null || c.stepBp != null || c.growthBp != null).toBe(true);
    }
  });
});
