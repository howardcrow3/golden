import { describe, expect, it } from "vitest";
import { barHeights, outcome, parseRuns, rankWords, shortMoney, sparkPoints } from "./futuresView";

describe("futuresView", () => {
  it("scales bars to the tallest", () => {
    expect(barHeights([0, 5, 10], 100)).toEqual([0, 50, 100]);
    expect(barHeights([1, 1000], 100)[0]).toBe(2);
  });
  it("draws a sparkline from zero up", () => {
    expect(sparkPoints([0, 10], 100, 20)).toBe("0.0,20.0 100.0,0.0");
    expect(sparkPoints([-5, 5], 100, 20, 10)).toBe("0.0,20.0 100.0,10.0");
    expect(sparkPoints([], 10, 10)).toBe("");
  });
  it("words outcomes and ranks", () => {
    expect(outcome(84, "$1M")).toBe("Ran out at 84");
    expect(outcome(null, "$1M")).toBe("Ends with $1M");
    expect(rankWords(0)).toBe("Worst");
    expect(rankWords(100)).toBe("Best");
    expect(rankWords(50)).toBe("Median");
    expect(rankWords(10)).toBe("Bottom 10%");
    expect(rankWords(90)).toBe("Top 10%");
  });
  it("shortens money", () => {
    expect(shortMoney(123_456_789)).toBe("$1.2M");
    expect(shortMoney(45_000_000)).toBe("$450K");
    expect(shortMoney(-90_000)).toBe("-$900");
  });
  it("reads the runs box", () => {
    expect(parseRuns("")).toBeNull();
    expect(parseRuns("1,000")).toBe(1000);
    expect(parseRuns("abc")).toBeNaN();
  });
});
