import { describe, expect, it } from "vitest";
import { acaAges } from "./acaAges";

describe("acaAges", () => {
  it("finds the first early retirement year and the ages then", () => {
    expect(acaAges([{ birthDate: "1966-05-01", retireAge: 60 }, { birthDate: "1968-01-01", retireAge: 62 }])).toEqual({ year: 2026, ages: [60, 58] });
  });
  it("returns null when nobody retires before 65", () => {
    expect(acaAges([{ birthDate: "1970-01-01", retireAge: 67 }])).toBeNull();
    expect(acaAges([{ birthDate: "", retireAge: 60 }])).toBeNull();
  });
  it("leaves out someone already 65", () => {
    expect(acaAges([{ birthDate: "1970-01-01", retireAge: 58 }, { birthDate: "1960-01-01", retireAge: 70 }])).toEqual({ year: 2028, ages: [58] });
  });
});
