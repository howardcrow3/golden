import { describe, expect, it } from "vitest";
import { fromForm, newStream, toForm } from "./household";
import type { Household } from "./api";

const h: Household = {
  people: [{ id: "p1", name: "You", birthDate: "1980-01-01", retireAge: 65, ssAnnualCents: 0 }],
  streams: [{ id: "s1", label: "Job", person: 0, annualCents: 10_000_000, startYear: null, endYear: null, contributionCents: 0 }],
  filing: "single",
  state: "WA",
  spendingCents: 5_000_000,
  events: [{ id: "e1", label: "Roof", year: 2030, cents: 1_000_000 }],
  cashCents: 0,
  taxableCents: 0,
  traditionalCents: 0,
  rothCents: 0,
  picks: {},
  children: [{ id: "c1", name: "Sam", birthYear: 2015, childcareCents: 0, collegeCents: 0 }],
} as Household;

describe("item ids survive the form", () => {
  it("keeps stream, event and child ids so alternate plans can name them", () => {
    const back = fromForm(toForm(h));
    expect(back.streams[0].id).toBe("s1");
    expect(back.events?.[0].id).toBe("e1");
    expect(back.children?.[0].id).toBe("c1");
  });

  it("sends a new item without an id for the engine to give", () => {
    const f = toForm(h);
    f.streams.push(newStream(false, 2026));
    const back = fromForm(f);
    expect(back.streams[1].id).toBeUndefined();
  });
});
