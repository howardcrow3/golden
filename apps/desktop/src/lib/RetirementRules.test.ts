import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Retirement from "./Retirement.svelte";
import type { Household } from "./api";
import { fromForm, toForm } from "./household";

const household: Household = {
  people: [{ name: "You", birthDate: "1981-06-15", retireAge: 62, ssAnnualCents: 3_800_000 }],
  streams: [{ label: "Salary", person: 0, annualCents: 18_000_000, startYear: null, endYear: null, contributionCents: 2_350_000 }],
  filing: "married_joint", state: "TX", spendingCents: 9_000_000, cashCents: 3_000_000,
  taxableCents: 15_000_000, traditionalCents: 60_000_000, rothCents: 12_000_000, picks: {},
  events: [{ label: "New roof", year: 2028, cents: 2_500_000 }],
  spendingRule: "fixed", withdrawalOrder: "standard", medicare: true,
};
const planResult = {
  successRate: 0.87, depletedYear: null, p10Cents: 1, p50Cents: 2, p90Cents: 3,
  years: [{ year: 2026, age: 45, balanceCents: 100, spendingCents: 1, taxesCents: 1 }, { year: 2027, age: 46, balanceCents: 200, spendingCents: 1, taxesCents: 1 }],
  realReturn: 0.04, volatility: 0.11, horizonAge: 95, ssClaimAge: 67,
};

describe("retirement spending rule and withdrawal order", () => {
  afterEach(cleanup);

  it("round-trips through the form, keeping planned events", () => {
    const back = fromForm(toForm(household));
    expect(back.events).toEqual(household.events);
    expect(back.spendingRule).toBe("fixed");
    expect(back.withdrawalOrder).toBe("standard");
    // A household saved before these existed gets the defaults.
    const old = { ...household, events: undefined, spendingRule: undefined, withdrawalOrder: undefined, medicare: undefined };
    const f = fromForm(toForm(old as unknown as Household));
    expect(f.events).toEqual([]);
    expect(f.spendingRule).toBe("fixed");
    expect(f.medicare).toBe(true);
  });

  it("saves the chosen rule and order, and does not drop planned events", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "household") return household;
      if (cmd === "assumptions") return [];
      if (cmd === "run_plan") return planResult;
      return undefined;
    };
    render(Retirement, { invoke });
    await fireEvent.change(await screen.findByLabelText("Spending rule"), { target: { value: "guardrails" } });
    await fireEvent.change(screen.getByLabelText("Withdrawal order"), { target: { value: "roth_first" } });
    await fireEvent.click(screen.getByRole("button", { name: "Run plan" }));
    await screen.findByTestId("success");
    const saved = (calls.find(([c]) => c === "save_household")![1] as { household: Household }).household;
    expect(saved.spendingRule).toBe("guardrails");
    expect(saved.withdrawalOrder).toBe("roth_first");
    expect(saved.events).toEqual(household.events);
  });

  it("saves a change on its own, with no Save button, sending what it read", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "household") return household;
      if (cmd === "assumptions") return [];
      if (cmd === "run_plan") return planResult;
      return undefined;
    };
    render(Retirement, { invoke });
    await fireEvent.change(await screen.findByLabelText("Spending rule"), { target: { value: "guardrails" } });
    expect(screen.queryByRole("button", { name: /^Save/ })).toBeNull();
    await waitFor(() => expect(calls.some(([c]) => c === "save_household")).toBe(true), { timeout: 3000 });
    const args = calls.find(([c]) => c === "save_household")![1] as { household: Household; loaded: Household };
    expect(args.household.spendingRule).toBe("guardrails");
    expect(args.loaded.spendingRule).toBe("fixed");
    await screen.findByTestId("retire-saved");
  });

  it("runs the plan with the chosen number of simulated futures", async () => {
    const runs: number[] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "household") return household;
      if (cmd === "assumptions") return [];
      if (cmd === "run_plan") {
        runs.push(args!.runs as number);
        return planResult;
      }
      return undefined;
    };
    render(Retirement, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Run plan" }));
    await screen.findByTestId("success");
    await fireEvent.change(screen.getByLabelText("Simulated futures"), { target: { value: "1000" } });
    await vi.waitFor(() => expect(runs).toEqual([400, 1000]));
  });
});

describe("retirement risk level and needs floor", () => {
  afterEach(cleanup);

  it("sets both market picks from one choice and saves the needs floor", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "household") return household;
      if (cmd === "assumptions") return [];
      if (cmd === "run_plan") return planResult;
      if (cmd === "needs_wants") return { months: 6, needsCents: 4_000_000, wantsCents: 1_000_000, rows: [{ category: "Rent", annualCents: 4_000_000, need: true, guessed: true }] };
      return undefined;
    };
    render(Retirement, { invoke });
    await fireEvent.change(await screen.findByLabelText("How you invest"), { target: { value: "gentle" } });
    await fireEvent.change(screen.getByLabelText("Spending rule"), { target: { value: "guardrails" } });
    await fireEvent.click(await screen.findByText("Never cut below my needs"));
    expect((screen.getByLabelText("Needs per year") as HTMLInputElement).value).toBe("40000");
    await fireEvent.click(screen.getByRole("button", { name: "Run plan" }));
    await screen.findByTestId("success");
    const saved = (calls.find(([c]) => c === "save_household")![1] as { household: Household }).household;
    expect(saved.picks).toMatchObject({ real_return: "Cautious", return_volatility: "Gentle" });
    expect(saved.needsCents).toBe(4_000_000);
  });
});

describe("retirement state move", () => {
  afterEach(cleanup);

  it("round-trips a move and refuses a bad state", () => {
    const f = toForm({ ...household, moveTo: { year: 2032, state: "FL" } });
    expect([f.moveYear, f.moveState]).toEqual(["2032", "FL"]);
    expect(fromForm(f).moveTo).toEqual({ year: 2032, state: "FL" });
    expect(fromForm(toForm(household)).moveTo).toBeUndefined();
    expect(() => fromForm({ ...f, moveState: "Florida" })).toThrow(/two letters/);
    expect(() => fromForm({ ...f, moveYear: "" })).toThrow(/year/);
  });

  it("saves a move typed on the page", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "household") return household;
      if (cmd === "assumptions") return [];
      if (cmd === "run_plan") return planResult;
      return undefined;
    };
    render(Retirement, { invoke });
    await fireEvent.input(await screen.findByLabelText("Move to state"), { target: { value: "nv" } });
    await fireEvent.input(screen.getByLabelText("Move year"), { target: { value: "2031" } });
    await fireEvent.click(screen.getByRole("button", { name: "Run plan" }));
    await screen.findByTestId("success");
    const saved = (calls.find(([c]) => c === "save_household")![1] as { household: Household }).household;
    expect(saved.moveTo).toEqual({ year: 2031, state: "NV" });
  });
});

describe("retirement match formula", () => {
  afterEach(cleanup);
  it("fills the employer match from a formula", async () => {
    const invoke = async (cmd: string) => (cmd === "household" ? household : cmd === "assumptions" ? [] : cmd === "run_plan" ? planResult : undefined);
    render(Retirement, { invoke });
    await fireEvent.input(await screen.findByLabelText("Match rate 1"), { target: { value: "50" } });
    await fireEvent.input(screen.getByLabelText("Match up to 1"), { target: { value: "6" } });
    await fireEvent.click(screen.getByLabelText("Use match formula 1"));
    // $180,000 pay, $23,500 saved: 50% of the first 6% ($10,800) is $5,400.
    expect((screen.getByLabelText("Employer match 1") as HTMLInputElement).value).toBe("5400");
  });
});

describe("accounts left alone until an age", () => {
  it("round-trips held accounts and refuses a bad age", () => {
    const f = toForm({ ...household, hold: { traditional: 60, roth: 65 } });
    expect([f.holdTaxable, f.holdTraditional, f.holdRoth]).toEqual(["", "60", "65"]);
    expect(fromForm(f).hold).toEqual({ traditional: 60, roth: 65 });
    expect(fromForm(toForm(household)).hold).toBeUndefined();
    expect(() => fromForm({ ...f, holdTaxable: "sixty" })).toThrow(/Taxable from age/);
    expect(() => fromForm({ ...f, holdRoth: "0" })).toThrow(/Roth from age/);
  });
});
