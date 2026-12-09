import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import StressTest from "./StressTest.svelte";

afterEach(cleanup);

describe("StressTest", () => {
  it("lists each bad stretch with whether the money lasts", async () => {
    const data = {
      retireYear: 2035,
      baseReturn: 0.04,
      rows: [
        { key: "steady", name: "Steady returns", what: "4.0% a year", succeeded: true, depletedYear: null, finalCents: 90_000_000 },
        { key: "crash", name: "A crash the year you retire", what: "Investments fall 30%", succeeded: false, depletedYear: 2061, finalCents: 0 },
      ],
    };
    render(StressTest, { invoke: vi.fn(async () => data) });
    expect((await screen.findByTestId("stress-test")).textContent).toContain("2035");
    expect(screen.getByTestId("stress-steady").textContent).toBe("Yes");
    expect(screen.getByTestId("stress-crash").textContent).toBe("Runs out in 2061");
    expect(screen.getByText("$900,000")).toBeTruthy();
  });
});
