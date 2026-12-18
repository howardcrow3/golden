import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import PortfolioReturns from "./PortfolioReturns.svelte";

afterEach(cleanup);

const report = {
  years: [
    { year: 2023, startCents: 10_000_000, endCents: 12_000_000, addedCents: 0, gainCents: 2_000_000, returnRate: 0.2, sp500Rate: 0.2606 },
    { year: 2024, startCents: 12_000_000, endCents: 13_200_000, addedCents: 0, gainCents: 1_200_000, returnRate: 0.1, sp500Rate: 0.2488 },
  ],
  yoursTotal: 0.32,
  sp500Total: 0.574,
  dataThrough: 2025,
};

describe("PortfolioReturns", () => {
  it("shows each year beside the S&P 500 and the compounded totals", async () => {
    render(PortfolioReturns, { invoke: async () => report });
    await waitFor(() => expect(screen.getAllByTestId("return-row")).toHaveLength(2));
    expect(screen.getAllByTestId("return-row")[0].textContent).toMatch(/2023.*20\.0%.*26\.1%/);
    expect(screen.getByTestId("returns-total").textContent).toMatch(/grew 32\.0% and the S&P 500 grew 57\.4%\. A mix/);
  });

  it("carries the year before's end and fills money added from transfers", async () => {
    const invoke = vi.fn(async (cmd: string, a?: Record<string, unknown>) => {
      if (cmd === "yearly_returns") return report;
      if (cmd === "suggested_added") return 600_000;
      if (cmd === "set_portfolio_year") return { ...report, years: [...report.years, { ...report.years[1], year: 2025 }] };
      return a;
    });
    render(PortfolioReturns, { invoke, today: new Date(2026, 5, 1) });
    await screen.findByTestId("portfolio-returns");
    await fireEvent.input(screen.getByLabelText("Return year"), { target: { value: "2025" } });
    await fireEvent.click(screen.getByRole("button", { name: "Fill added from transfers" }));
    await waitFor(() => expect((screen.getByLabelText("Money added") as HTMLInputElement).value).toBe("6000.00"));
    await fireEvent.input(screen.getByLabelText("End value"), { target: { value: "150000" } });
    await fireEvent.keyDown(screen.getByLabelText("End value"), { key: "Enter" });
    expect(invoke).toHaveBeenCalledWith("set_portfolio_year", { year: { year: 2025, startCents: null, endCents: 15_000_000, addedCents: 600_000 } });
    await waitFor(() => expect(screen.getAllByTestId("return-row")).toHaveLength(3));
  });

  it("has no Save button and loads a clicked year into the top row to correct it", async () => {
    render(PortfolioReturns, { invoke: async () => report });
    await waitFor(() => expect(screen.getAllByTestId("return-row")).toHaveLength(2));
    expect(screen.queryByRole("button", { name: /save/i })).toBeNull();
    await fireEvent.click(screen.getAllByTestId("return-row")[1]);
    expect((screen.getByLabelText("Return year") as HTMLInputElement).value).toBe("2024");
    expect((screen.getByLabelText("End value") as HTMLInputElement).value).toBe("132000.00");
  });

  it("asks for a starting value when the year before isn't entered", async () => {
    const invoke = vi.fn(async () => ({ ...report, years: [] }));
    render(PortfolioReturns, { invoke, today: new Date(2026, 5, 1) });
    await screen.findByTestId("portfolio-returns");
    await fireEvent.input(screen.getByLabelText("End value"), { target: { value: "150000" } });
    await fireEvent.keyDown(screen.getByLabelText("End value"), { key: "Enter" });
    expect(screen.getByRole("alert").textContent).toContain("January 1, 2025");
    expect(invoke).not.toHaveBeenCalledWith("set_portfolio_year", expect.anything());
  });
});
