import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import AcaCover from "./AcaCover.svelte";

afterEach(cleanup);

const est = { benchmarkCents: 3_185_000, fplPercent: 236.4, expectedCents: 400_000, creditCents: 2_785_000, netCents: 400_000, netPerPersonCents: 200_000, cliffCents: 8_460_000, medicaidLikely: false };
const people = [{ birthDate: "1966-05-01", retireAge: 60 }, { birthDate: "1966-01-01", retireAge: 60 }];

describe("AcaCover", () => {
  it("estimates cover for an early retirement and offers the per-person figure", async () => {
    const invoke = vi.fn(async (_c: string, _a?: Record<string, unknown>) => est);
    const onuse = vi.fn();
    render(AcaCover, { people, householdSize: 2, income: "50,000", invoke, onuse });
    const box = await screen.findByTestId("aca-cover");
    await waitFor(() => expect(box.textContent).toContain("$27,850"));
    expect(invoke).toHaveBeenCalledWith("aca_estimate", { ages: [60, 60], householdSize: 2, incomeCents: 5_000_000 });
    await fireEvent.click(screen.getByText(/Use \$2,000 a person/));
    expect(onuse).toHaveBeenCalledWith("2000");
  });

  it("re-estimates when the income changes and says when there is no credit", async () => {
    const invoke = vi.fn(async (_c: string, a?: Record<string, unknown>) => ((a!.incomeCents as number) > 8_000_000 ? { ...est, fplPercent: 425, creditCents: 0, netCents: est.benchmarkCents } : est));
    render(AcaCover, { people, householdSize: 2, income: "50,000", invoke });
    await fireEvent.input(await screen.findByLabelText("Income before Medicare"), { target: { value: "90000" } });
    await waitFor(() => expect(screen.getByTestId("aca-cover").textContent).toContain("no credit in 2026"));
  });

  it("shows nothing when nobody retires before 65", () => {
    render(AcaCover, { people: [{ birthDate: "1970-01-01", retireAge: 66 }], householdSize: 1, income: "50,000", invoke: vi.fn() });
    expect(screen.queryByTestId("aca-cover")).toBeNull();
  });
});
