import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import SimulatedFutures from "./SimulatedFutures.svelte";

afterEach(cleanup);

function fut(trial: number, finalCents: number, depletedAge: number | null, percentile: number) {
  return {
    trial,
    percentile,
    finalCents,
    depletedYear: depletedAge === null ? null : 2026 + depletedAge - 60,
    depletedAge,
    balances: [100000000, depletedAge === null ? finalCents : 0],
    averageReturn: 0.04,
    earlyReturn: 0.03,
    worstReturn: -0.2,
    worstYear: 2027,
  };
}

function view(example = true, ranOut = true) {
  const futures = ranOut
    ? [fut(3, 0, 84, 0), fut(1, 50000000, null, 50), fut(2, 300000000, null, 100)]
    : [fut(3, 10000000, null, 0), fut(1, 50000000, null, 50), fut(2, 300000000, null, 100)];
  return {
    example,
    defaultRuns: 500,
    defaultSeed: 20260101,
    runs: 3,
    seed: 20260101,
    successRate: ranOut ? 2 / 3 : 1,
    realReturn: 0.04,
    volatility: 0.12,
    horizonAge: 95,
    startYear: 2026,
    startAge: 60,
    groups: ranOut
      ? [
          { label: "Ran out of money", ranOut: true, fromCents: 0, toCents: 0, members: [0] },
          { label: "$0 to $300K", ranOut: false, fromCents: 0, toCents: 30000000, members: [] },
          { label: "$300K to $3.0M", ranOut: false, fromCents: 30000000, toCents: 300000000, members: [1, 2] },
        ]
      : [{ label: "$0 to $3.0M", ranOut: false, fromCents: 0, toCents: 300000000, members: [0, 1, 2] }],
    futures,
    best: 2,
    median: 1,
    worst: 0,
    depletionAges: ranOut ? [{ age: 84, count: 1 }] : [],
    medianDepletionAge: ranOut ? 84 : null,
    typicalEarlyReturn: 0.04,
  };
}

function detail(trial: number) {
  const f = view().futures.find((x) => x.trial === trial)!;
  return {
    summary: f,
    rows: [
      { year: 2026, age: 60, marketReturn: 0.05, startCents: 100000000, incomeCents: 0, spendingCents: 6000000, taxesCents: 500000, withdrawalsCents: 6500000, endCents: 100000000, short: false },
    ],
    story: [f.depletedAge ? `Savings ran out in ${f.depletedYear}, at age ${f.depletedAge}.` : "The money lasted the whole plan."],
  };
}

function fake(v = view()) {
  return vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "simulated_futures") return { ...v, runs: (args?.runs as number) ?? v.runs };
    if (cmd === "simulated_future") return detail(args!.trial as number);
    throw new Error(cmd);
  });
}

describe("SimulatedFutures", () => {
  it("works with no data: shows the example plan's futures and the median one", async () => {
    const invoke = fake();
    render(SimulatedFutures, { invoke });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Simulated futures");
    await screen.findByTestId("futures-example");
    expect(screen.getByTestId("futures-rate").textContent).toBe("67%");
    await waitFor(() => expect(screen.getByTestId("future-story").textContent).toContain("lasted"));
    expect(invoke).toHaveBeenCalledWith("simulated_futures", { runs: null, seed: null });
  });

  it("jumps to the worst future and explains it", async () => {
    const invoke = fake();
    render(SimulatedFutures, { invoke });
    await screen.findByTestId("futures-rate");
    await fireEvent.click(screen.getByRole("button", { name: "Worst" }));
    await waitFor(() => expect(screen.getByTestId("future-story").textContent).toContain("ran out"));
    expect(screen.getByText("Ran out of money")).toBeTruthy();
  });

  it("lists a bar's futures when it is picked", async () => {
    const invoke = fake();
    render(SimulatedFutures, { invoke });
    await screen.findByTestId("futures-rate");
    await fireEvent.click(screen.getByRole("option", { name: /Ran out of money/ }));
    await waitFor(() => expect(screen.getAllByTestId("future-row")).toHaveLength(1));
    expect(screen.getAllByTestId("future-row")[0].textContent).toContain("Ran out at 84");
  });

  it("reruns with the runs asked for, and rejects nonsense", async () => {
    const invoke = fake();
    render(SimulatedFutures, { invoke });
    await screen.findByTestId("futures-rate");
    await fireEvent.input(screen.getByLabelText("Futures to run"), { target: { value: "abc" } });
    await fireEvent.click(screen.getByRole("button", { name: "Run again" }));
    expect(screen.getByRole("alert").textContent).toContain("whole numbers");
    await fireEvent.input(screen.getByLabelText("Futures to run"), { target: { value: "1,000" } });
    await fireEvent.click(screen.getByRole("button", { name: "Run again" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("simulated_futures", { runs: 1000, seed: null }));
    expect(screen.getByRole("button", { name: "Use defaults" })).toBeTruthy();
  });

  it("says so when no future runs out", async () => {
    render(SimulatedFutures, { invoke: fake(view(false, false)) });
    await screen.findByTestId("no-depletion");
    expect(screen.queryByTestId("futures-example")).toBeNull();
  });
});
