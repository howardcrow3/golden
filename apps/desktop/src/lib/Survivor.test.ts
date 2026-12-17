import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Survivor from "./Survivor.svelte";
import type { SurvivorCase, SurvivorOutlook, SurvivorRow } from "./api";

afterEach(cleanup);

const years = (n: number) => Array.from({ length: n }, (_, i) => ({ year: 2026 + i, age: 45 + i, socialSecurityCents: 0, spendingCents: 9_000_000, taxesCents: 1_000_000, balanceCents: 50_000_000 }));
const kase = (key: string, extra: Partial<SurvivorCase> = {}): SurvivorCase => ({
  key,
  label: key === "both" ? "Both partners" : `If someone dies at 85`,
  dies: key === "both" ? null : Number(key.slice(-1)),
  deathYear: key === "both" ? null : 2066,
  deathAge: key === "both" ? null : 85,
  survivor: key === "both" ? null : "Other",
  successRate: 0.9,
  depletedYear: null,
  finalCents: 100_000_000,
  socialSecurityAfterCents: 3_800_000,
  spendingAfterCents: 6_300_000,
  taxesAfterCents: 900_000,
  filingAfter: key === "both" ? "married_joint" : "single",
  insuranceNeededCents: 0,
  years: years(5),
  ...extra,
});
function outlook(over: Partial<SurvivorOutlook> = {}): SurvivorOutlook {
  return {
    settings: { person: 0, deathAge: 85, spendingBp: 7000, pensionBp: 5000, finalCents: 1_500_000 },
    assumed: ["deathAge", "spendingBp", "pensionBp", "finalCents"],
    assumedPartner: true,
    partners: ["You", "Your partner (assumed)"],
    inPlan: false,
    cases: [kase("both"), kase("dies-0", { depletedYear: 2080, insuranceNeededCents: 25_000_000 }), kase("dies-1")],
    ...over,
  };
}
function fake(first = outlook()) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "survivor_outlook") return first;
    if (cmd === "save_survivor") {
      const row = args?.row as SurvivorRow | null;
      return outlook({ assumedPartner: false, partners: ["You", "Sam"], inPlan: !!row?.on, assumed: row?.deathAge ? ["spendingBp", "pensionBp", "finalCents"] : first.assumed, settings: { ...first.settings, ...(row ?? {}) } });
    }
    throw new Error(cmd);
  };
  return { invoke, calls };
}

describe("Surviving partner", () => {
  it("works with no data entry: an assumed partner, three cases and labelled assumptions", async () => {
    const { invoke } = fake();
    render(Survivor, { invoke });
    await waitFor(() => expect(screen.getByTestId("case-both")).toBeTruthy());
    expect(screen.getByTestId("assumed-partner").textContent).toContain("assumes a partner");
    expect(screen.getByTestId("case-dies-0").textContent).toContain("Money runs out in 2080");
    expect(screen.getByTestId("insurance-dies-0").textContent).toContain("$250,000");
    expect(screen.getByTestId("case-dies-1").textContent).toContain("Single");
    // Four settings plus the key in the hint.
    expect(screen.getAllByText("assumed").length).toBe(5);
    expect(screen.queryByLabelText("Count the death in the plan being viewed")).toBeNull();
  });

  it("saves a changed age only, keeping the other defaults as defaults", async () => {
    const { invoke, calls } = fake();
    render(Survivor, { invoke });
    await waitFor(() => screen.getByLabelText("Age at death"));
    await fireEvent.input(screen.getByLabelText("Age at death"), { target: { value: "78" } });
    // No Save button: it saves on its own.
    expect(screen.queryByText("Save and recalculate")).toBeNull();
    await waitFor(() => expect(calls.some(([c]) => c === "save_survivor")).toBe(true), { timeout: 3000 });
    const row = calls.find(([c]) => c === "save_survivor")![1]!.row as SurvivorRow;
    expect(row).toEqual({ person: 0, deathAge: 78 });
  });

  it("counts the death in the viewed plan once a partner is entered", async () => {
    const { invoke, calls } = fake(outlook({ assumedPartner: false, partners: ["You", "Sam"] }));
    render(Survivor, { invoke });
    await waitFor(() => screen.getByLabelText("Who dies"));
    await fireEvent.change(screen.getByLabelText("Who dies"), { target: { value: "1" } });
    await fireEvent.click(screen.getByLabelText("Count the death in the plan being viewed"));
    await waitFor(() => expect(calls.some(([c, a]) => c === "save_survivor" && (a?.row as SurvivorRow)?.on)).toBe(true));
    expect(calls.find(([c, a]) => c === "save_survivor" && (a?.row as SurvivorRow)?.on)![1]!.row).toEqual({ person: 1, on: true });
  });

  it("refuses a bad age", async () => {
    const { invoke } = fake();
    render(Survivor, { invoke });
    await waitFor(() => screen.getByLabelText("Age at death"));
    await fireEvent.input(screen.getByLabelText("Age at death"), { target: { value: "5" } });
    await waitFor(() => expect(screen.getByTestId("survivor-status").textContent).toContain("between 18 and 120"), { timeout: 3000 });
  });
});
