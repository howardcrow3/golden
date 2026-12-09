import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Interview from "./Interview.svelte";
import { missing, startForm } from "./interview";
import { toForm } from "./household";

afterEach(cleanup);

const sample = {
  people: [{ id: "", name: "You", birthDate: "1981-06-15", retireAge: 62, ssAnnualCents: 3800000 }],
  streams: [{ label: "Salary", person: 0, annualCents: 18000000, contributionCents: 2350000 }],
  filing: "married_joint",
  state: "TX",
  spendingCents: 9000000,
  cashCents: 3000000,
  taxableCents: 15000000,
  traditionalCents: 60000000,
  rothCents: 12000000,
  picks: {},
};
const prefill = {
  cashCents: 1200000,
  taxableCents: 0,
  traditionalCents: 2500000,
  rothCents: 700000,
  accounts: [
    { name: "Everyday", bucket: "cash", cents: 1200000 },
    { name: "Work 401(k)", bucket: "traditional", cents: 2500000 },
  ],
  spendingCents: 6400000,
  spendingMonths: 6,
  debtsCents: 0,
};
const result = { successRate: 0.82, depletedYear: null, p10Cents: 0, p50Cents: 0, p90Cents: 0, years: [], realReturn: 0.04, volatility: 0.11, horizonAge: 95, ssClaimAge: 67 };

function fake(saved = false) {
  return vi.fn(async (c: string, _a?: unknown) => {
    if (c === "household") return sample;
    if (c === "household_is_saved") return saved;
    if (c === "interview_prefill") return prefill;
    if (c === "preview_household") return result;
    return undefined;
  });
}

describe("startForm", () => {
  it("clears the example and starts from your accounts and statements", () => {
    const f = startForm(toForm(sample as never), true, prefill as never);
    expect(f.people).toHaveLength(1);
    expect(f.people[0].birthDate).toBe("");
    expect(f.streams).toEqual([]);
    expect(f.cash).toBe("12,000");
    expect(f.traditional).toBe("25,000");
    expect(f.spending).toBe("64,000");
    expect(missing(f)).toContain("a birth date for you");
  });

  it("keeps your own saved household as it is", () => {
    const f = startForm(toForm(sample as never), false, prefill as never);
    expect(f.people[0].birthDate).toBe("1981-06-15");
    expect(f.cash).toBe("30,000");
    expect(f.spending).toBe("90,000");
    expect(missing(f)).toEqual([]);
  });
});

describe("Interview", () => {
  it("walks the six steps with a live result and saves", async () => {
    const invoke = fake();
    const ondone = vi.fn();
    render(Interview, { invoke, ondone });
    // Step 1: people. No result until there's a birth date.
    await fireEvent.input(await screen.findByLabelText("Person 1 birth date"), { target: { value: "1980-03-02" } });
    await waitFor(() => expect(screen.getByTestId("live-result").textContent).toContain("82%"), { timeout: 2000 });
    expect(invoke).toHaveBeenCalledWith("preview_household", expect.objectContaining({ runs: 200 }));
    await fireEvent.click(screen.getByText("Next"));
    expect((screen.getByLabelText("Your state") as HTMLInputElement).value).toBe("TX");
    await fireEvent.click(screen.getByText("Next"));
    expect(screen.getByTestId("from-accounts").textContent).toContain("Work 401(k) (traditional)");
    await fireEvent.click(screen.getByText("Next"));
    await fireEvent.input(await screen.findByLabelText("Person 1 pay"), { target: { value: "120,000" } });
    await fireEvent.click(screen.getByText("Next"));
    expect(screen.getByTestId("from-statements").textContent).toContain("$64,000 a year");
    await fireEvent.click(screen.getByText("Next"));
    await fireEvent.change(screen.getByLabelText("Plan until age"), { target: { value: "Age 100" } });
    await fireEvent.change(screen.getByLabelText("What do you most want to know"), { target: { value: "retire" } });
    await fireEvent.click(screen.getByText("Save my plan"));
    await waitFor(() => expect(ondone).toHaveBeenCalled());
    expect(localStorage.getItem("golden.focus")).toBe("retire");
    const saved = invoke.mock.calls.find(([c]) => c === "save_household")![1] as unknown as { household: { people: { birthDate: string }[]; streams: { annualCents: number; label: string }[]; picks: Record<string, string>; cashCents: number } };
    expect(saved.household.people[0].birthDate).toBe("1980-03-02");
    expect(saved.household.streams[0]).toMatchObject({ label: "Pay", annualCents: 12000000 });
    expect(saved.household.picks.horizon_age).toBe("Age 100");
    expect(saved.household.cashCents).toBe(1200000);
  });

  it("won't save without what the plan needs", async () => {
    const invoke = fake();
    render(Interview, { invoke });
    await fireEvent.click(await screen.findByText("Save and finish later"));
    expect((await screen.findByRole("alert")).textContent).toContain("a birth date for you");
    expect(invoke).not.toHaveBeenCalledWith("save_household", expect.anything());
  });
});
