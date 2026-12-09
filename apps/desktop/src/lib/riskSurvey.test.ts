import { describe, expect, it } from "vitest";
import { profileFrom } from "./riskSurvey";

describe("risk survey", () => {
  it("needs every answer", () => {
    expect(profileFrom([1, null, 1])).toBeNull();
    expect(profileFrom([1])).toBeNull();
  });
  it("maps answers to a profile", () => {
    expect(profileFrom([0, 0, 1])).toBe("conservative");
    expect(profileFrom([1, 1, 1])).toBe("moderate");
    expect(profileFrom([2, 2, 1])).toBe("aggressive");
  });
  it("never says aggressive for someone who would sell in a fall", () => {
    expect(profileFrom([0, 2, 2])).toBe("moderate");
  });
});
