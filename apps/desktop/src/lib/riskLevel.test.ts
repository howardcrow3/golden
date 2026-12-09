import { describe, expect, it } from "vitest";
import { riskOf, withRisk } from "./riskLevel";

describe("risk level", () => {
  it("reads the level from the picks, with the likeliest as default", () => {
    expect(riskOf({})).toBe("balanced");
    expect(riskOf({ real_return: "Cautious", return_volatility: "Gentle" })).toBe("gentle");
    expect(riskOf({ real_return: "Optimistic" })).toBe("custom");
  });
  it("sets both assumptions and keeps other picks", () => {
    const p = withRisk({ horizon_age: "100" }, "aggressive");
    expect(p).toEqual({ horizon_age: "100", real_return: "Optimistic", return_volatility: "Aggressive" });
    expect(riskOf(p)).toBe("aggressive");
  });
});
