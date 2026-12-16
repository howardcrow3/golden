import { describe, expect, it } from "vitest";
import type { PlanVsActual } from "./api";
import { band, chartPoints, headline, line, niceTicks, parseRate, scales, startReason } from "./planActual";

const base: PlanVsActual = {
  example: false,
  start: "2026-01-01",
  defaultStart: "2026-01-01",
  startSource: "statements",
  inflation: 0.025,
  defaultInflation: 0.025,
  startSavingsCents: 100,
  months: [
    { month: "2026-01", end: "2026-01-31", actualCents: 100, netWorthCents: 100, planCents: 100, lowCents: 100, highCents: 100 },
    { month: "2026-02", end: "2026-02-28", actualCents: 150, netWorthCents: 150, planCents: 120, lowCents: 110, highCents: 130 },
  ],
  aheadPath: [
    { date: "2027-01-31", age: 61, planCents: 300, lowCents: 200, highCents: 400 },
    { date: "2040-01-31", age: 74, planCents: 900, lowCents: 500, highCents: 1500 },
  ],
  aheadCents: 30,
  aheadShare: 0.25,
  status: "ahead",
  withinRange: false,
  checkIns: [],
};

describe("planVsActual", () => {
  it("joins the months and the path ahead, cut at the years asked for", () => {
    expect(chartPoints(base, 10).map((p) => p.plan)).toEqual([100, 120, 300]);
    expect(chartPoints(base, null)).toHaveLength(4);
    expect(chartPoints(base, null)[1].actual).toBe(150);
    expect(chartPoints(base, null)[2].actual).toBeNull();
  });
  it("starts from the start savings when there are no months", () => {
    const pts = chartPoints({ ...base, months: [] }, null);
    expect(pts[0].plan).toBe(100);
    expect(pts[0].actual).toBeNull();
  });
  it("scales to the box", () => {
    const pts = chartPoints(base, null);
    const s = scales(pts, 100, 50);
    expect(s.x(pts[0].t)).toBe(0);
    expect(s.x(pts[pts.length - 1].t)).toBe(100);
    expect(s.y(0)).toBe(50);
    expect(s.y(1500)).toBe(0);
    expect(line([{ t: pts[0].t, v: 0 }], s)).toBe("0.0,50.0");
    expect(band(pts, s).split(" ")).toHaveLength(pts.length * 2);
  });
  it("picks round gridlines", () => {
    expect(niceTicks(108_201_600)).toEqual([50_000_000, 100_000_000]);
    expect(niceTicks(0)).toEqual([]);
    expect(niceTicks(400)).toEqual([100, 200, 300, 400]);
  });
  it("words the headline, the start and the inflation box", () => {
    expect(headline(base)).toBe("ahead of the plan");
    expect(headline({ ...base, status: "no data" })).toBe("");
    expect(startReason("tracking")).toContain("tracking");
    expect(parseRate("2.5%")).toBeCloseTo(0.025);
    expect(parseRate("")).toBeNull();
    expect(parseRate("x")).toBeNaN();
  });
});
