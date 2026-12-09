import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Rental from "./Rental.svelte";

afterEach(cleanup);

describe("Rental", () => {
  it("shows the numbers and adds the rent to the plan", async () => {
    const onadd = vi.fn();
    render(Rental, { onadd });
    await fireEvent.click(screen.getByText("Check a rental property"));
    expect(screen.getByTestId("rental-result").textContent).toContain("Net operating income");
    await fireEvent.input(screen.getByLabelText("Monthly rent"), { target: { value: "1,000" } });
    expect(screen.getByTestId("rental-flow").classList.contains("bad")).toBe(true);
    await fireEvent.input(screen.getByLabelText("Monthly rent"), { target: { value: "3,000" } });
    await fireEvent.click(screen.getByText(/Add .* a year of rent to the plan/));
    expect(onadd).toHaveBeenCalledWith("Rental income", expect.any(Number));
    expect(onadd.mock.calls[0][1]).toBeGreaterThan(0);
  });
  it("asks for numbers when one is not", async () => {
    render(Rental, {});
    await fireEvent.click(screen.getByText("Check a rental property"));
    await fireEvent.input(screen.getByLabelText("Rental price"), { target: { value: "lots" } });
    expect(screen.getByText("Enter dollar amounts and percentages.")).toBeTruthy();
  });
});
