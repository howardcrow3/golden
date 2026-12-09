import { describe, expect, it } from "vitest";
import { ageAtYearEnd, limitHint, limitsFor } from "./limits";

describe("contribution limits", () => {
  it("reads age at year end", () => {
    expect(ageAtYearEnd("1970-06-01", 2026)).toBe(56);
    expect(ageAtYearEnd("")).toBeNull();
    expect(ageAtYearEnd("junk")).toBeNull();
  });

  it("uses the base limits under 50", () => {
    const l = limitsFor(40);
    expect(l.deferral).toBe(2_450_000);
    expect(l.ira).toBe(750_000);
    expect(l.hsaSelf).toBe(440_000);
    expect(l.hsaFamily).toBe(875_000);
  });

  it("adds catch-ups at 50, 55 and 60 to 63", () => {
    expect(limitsFor(50).deferral).toBe(3_250_000);
    expect(limitsFor(50).ira).toBe(860_000);
    expect(limitsFor(55).hsaSelf).toBe(540_000);
    expect(limitsFor(61).deferral).toBe(3_575_000);
    expect(limitsFor(64).deferral).toBe(3_250_000);
    expect(limitsFor(null).deferral).toBe(2_450_000);
  });

  it("flags saving above the limits", () => {
    expect(limitHint(40, 1_000_000, null).over).toBe(false);
    const h = limitHint(40, 5_000_000, null);
    expect(h.over).toBe(true);
    expect(h.text).toContain("more than");
    expect(limitHint(40, null, 900_000).over).toBe(true);
    expect(limitHint(40, null, null).text).toContain("2026 limits: 401(k) $24,500");
  });
});
