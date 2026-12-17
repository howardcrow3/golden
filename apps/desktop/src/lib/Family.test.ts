import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Family from "./Family.svelte";
import Settings from "./Settings.svelte";
import { queueFamilyPerson } from "./familyPrefill";
import type { Household, LifeEvent } from "./api";

afterEach(cleanup);

const base: Household = {
  people: [{ id: "aaa", name: "Alex", birthDate: "1965-03-10", retireAge: 63, ssAnnualCents: 3_000_000 }],
  streams: [{ label: "Salary", person: 0, annualCents: 10_000_000, startYear: null, endYear: null, contributionCents: 0 }],
  filing: "married_joint",
  state: "TX",
  spendingCents: 6_000_000,
  events: [],
  cashCents: 0,
  taxableCents: 0,
  traditionalCents: 0,
  rothCents: 0,
  picks: {},
  spendingRule: "fixed",
  withdrawalOrder: "standard",
  medicare: true,
  children: [{ name: "Kim", birthYear: 2012, birthDate: "2012-08-20", childcareCents: 0, collegeCents: 3_000_000 }],
} as unknown as Household;

const timeline: LifeEvent[] = [
  { key: "retire", whoId: "aaa", who: "Alex", kind: "adult", label: "Plans to retire", year: 2028, age: "63", date: "2028-03-10" },
  { key: "college_start", whoId: "child-0", who: "Kim", kind: "child", label: "Starts college (4 years planned)", year: 2030, age: "18", date: "2030-08-20" },
  { key: "medicare", whoId: "aaa", who: "Alex", kind: "adult", label: "Medicare eligibility", year: 2030, age: "65", date: "2030-03-10" },
];

function fake(saved = true) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  let h = structuredClone(base);
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "household") return h;
    if (cmd === "household_is_saved") return saved;
    if (cmd === "family_timeline") return timeline;
    if (cmd === "save_household") { h = args?.household as Household; return null; }
    return null;
  };
  return { invoke, calls };
}

describe("Family settings", () => {
  it("shows adults, dependents and the timeline grouped by year", async () => {
    const { invoke } = fake();
    render(Family, { invoke });
    expect(await screen.findByTestId("family-timeline")).toBeTruthy();
    expect(screen.getAllByTestId("family-adult")).toHaveLength(1);
    expect(screen.getAllByTestId("family-child")).toHaveLength(1);
    expect((screen.getByLabelText("Dependent 1 birth date") as HTMLInputElement).value).toBe("2012-08-20");
    expect(screen.getByTestId("life-child-0-college_start").textContent).toContain("2030");
    // The second 2030 row does not repeat the year.
    expect(screen.getByTestId("life-aaa-medicare").querySelector("th")?.textContent).toBe("");
    expect(screen.queryByTestId("family-example")).toBeNull();
  });

  it("saves a new dependent with college plans into the same household and tells other screens", async () => {
    const { invoke, calls } = fake(false);
    let told = 0;
    const on = () => told++;
    window.addEventListener("golden:household-saved", on);
    render(Family, { invoke });
    expect(await screen.findByTestId("family-example")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Add a child or dependent" }));
    await fireEvent.input(screen.getByLabelText("Dependent 2 name"), { target: { value: "Lee" } });
    await fireEvent.input(screen.getByLabelText("Dependent 2 birth date"), { target: { value: "2020-01-05" } });
    await fireEvent.input(screen.getByLabelText("Dependent 2 college start age"), { target: { value: "19" } });
    // No Save button: it saves on its own a moment after typing stops.
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
    await screen.findByTestId("family-saved", {}, { timeout: 3000 });
    window.removeEventListener("golden:household-saved", on);
    const saved = calls.find(([c]) => c === "save_household")?.[1]?.household as Household;
    expect(saved.children?.[1]).toMatchObject({ name: "Lee", birthYear: 2020, birthDate: "2020-01-05", collegeAge: 19 });
    // Nothing else in the household is lost.
    expect(saved.streams).toHaveLength(1);
    expect(saved.people[0].id).toBe("aaa");
    expect(told).toBe(1);
  });

  it("names the field when a value is wrong, and saves nothing", async () => {
    const { invoke, calls } = fake();
    render(Family, { invoke });
    await screen.findByTestId("family-timeline");
    await fireEvent.input(screen.getByLabelText("Dependent 1 college years"), { target: { value: "20" } });
    expect((await screen.findByTestId("family-waiting", {}, { timeout: 3000 })).textContent).toMatch(/Kim years of college/);
    expect(calls.some(([c]) => c === "save_household")).toBe(false);
  });

  it("adds people a statement named, for the person to finish and save", async () => {
    queueFamilyPerson({ name: "Jordan Sample", role: "joint owner", accounts: ["Fidelity Joint brokerage 2300"] });
    queueFamilyPerson({ name: "Sam Sample", role: "child", accounts: ["Fidelity Custodial 1234"] });
    const { invoke, calls } = fake();
    render(Family, { invoke });
    expect((await screen.findByTestId("family-added")).textContent).toContain("Added Jordan Sample, Sam Sample from a statement");
    expect((screen.getByLabelText("Adult 2 name") as HTMLInputElement).value).toBe("Jordan Sample");
    expect((screen.getByLabelText("Dependent 2 name") as HTMLInputElement).value).toBe("Sam Sample");
    // A birth year is needed before it saves.
    expect((await screen.findByTestId("family-waiting", {}, { timeout: 3000 })).textContent).toMatch(/Sam Sample birth year/);
    expect(calls.some(([c]) => c === "save_household")).toBe(false);
    await fireEvent.input(screen.getByLabelText("Dependent 2 birth year"), { target: { value: "2015" } });
    await screen.findByTestId("family-saved", {}, { timeout: 3000 });
    const saved = calls.find(([c]) => c === "save_household")?.[1]?.household as Household;
    expect(saved.people.map((p) => p.name)).toEqual(["Alex", "Jordan Sample"]);
    expect(saved.children?.[1]).toMatchObject({ name: "Sam Sample", birthYear: 2015 });
    expect(screen.queryByTestId("family-added")).toBeNull();
  });

  it("saves a typed birth date without a Save button, sending what it read so nothing newer is undone", async () => {
    const { invoke, calls } = fake();
    render(Family, { invoke });
    await screen.findByTestId("family-timeline");
    await fireEvent.input(screen.getByLabelText("Adult 1 birth date"), { target: { value: "1962-04-02" } });
    await waitFor(() => expect(calls.some(([c]) => c === "save_household")).toBe(true), { timeout: 3000 });
    const args = calls.find(([c]) => c === "save_household")?.[1] as { household: Household; loaded: Household };
    expect(args.household.people[0].birthDate).toBe("1962-04-02");
    expect(args.loaded.people[0].birthDate).toBe("1965-03-10");
  });

  it("saves straight away when Settings closes mid-typing", async () => {
    const { invoke, calls } = fake();
    const r = render(Family, { invoke });
    await screen.findByTestId("family-timeline");
    await fireEvent.input(screen.getByLabelText("Adult 1 birth date"), { target: { value: "1963-05-06" } });
    r.unmount();
    await waitFor(() => expect(calls.some(([c]) => c === "save_household")).toBe(true));
    const args = calls.find(([c]) => c === "save_household")?.[1] as { household: Household };
    expect(args.household.people[0].birthDate).toBe("1963-05-06");
  });

  it("is the first Settings tab", () => {
    render(Settings, { onclose: () => {} });
    expect(screen.getAllByRole("tab")[0].textContent).toBe("Family");
  });
});
