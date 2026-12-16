import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Separation from "./Separation.svelte";

afterEach(cleanup);

const outlook = { year: 2028, partner: "Sam", yoursCents: 45_000_000, theirsCents: 45_000_000, yourIncomeCents: 18_000_000, theirIncomeCents: 9_000_000, yourSpendingCents: 6_390_000, theirSpendingCents: 6_390_000, supportCents: 0, filingAfter: "single", on: false };

function mock() {
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "separation_view") return { row: { person: 1, year: 2028, childrenWithYou: true }, outlook, assumed: true };
    if (cmd === "plan_separation") return 3;
    if (cmd === "save_separation") return { row: args!.row, outlook: { ...outlook, on: true }, assumed: false };
    return null;
  });
  return invoke;
}

describe("Separation", () => {
  it("shows both households with the defaults before anything is typed", async () => {
    render(Separation, { invoke: mock(), people: [{ name: "Alex" }, { name: "Sam" }] });
    expect(await screen.findByText("Plan a separation")).toBeTruthy();
    expect(screen.getByText(/Golden's defaults are filled in/)).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Sam" })).toBeTruthy();
    expect(screen.getAllByText("$450,000").length).toBe(2);
    expect((screen.getByLabelText("Separation year") as HTMLInputElement).value).toBe("2028");
  });

  it("makes an alternate plan with support and costs", async () => {
    const invoke = mock();
    render(Separation, { invoke, people: [{ name: "Alex" }, { name: "Sam" }] });
    await screen.findByText("Plan a separation");
    await fireEvent.input(screen.getByLabelText("Your share of accounts"), { target: { value: "60" } });
    await fireEvent.input(screen.getByLabelText("Separation costs"), { target: { value: "20,000" } });
    await fireEvent.input(screen.getByLabelText("Child support per year"), { target: { value: "12,000" } });
    await fireEvent.click(screen.getByRole("button", { name: "Try it as an alternate plan" }));
    expect(invoke).toHaveBeenCalledWith("plan_separation", { row: { on: true, person: 1, year: 2028, childrenWithYou: true, keepBp: 6000, costsCents: 2_000_000, childSupportCents: -1_200_000 } });
    expect(await screen.findByText(/Made an alternate plan/)).toBeTruthy();
  });

  it("explains a bad entry and saves in the viewed plan", async () => {
    const invoke = mock();
    const onsaved = vi.fn();
    render(Separation, { invoke, people: [{ name: "Alex" }, { name: "Sam" }], onsaved });
    await screen.findByText("Plan a separation");
    await fireEvent.input(screen.getByLabelText("Your share of accounts"), { target: { value: "150" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save in the plan I'm viewing" }));
    expect(screen.getByRole("alert").textContent).toContain("0 to 100");
    await fireEvent.input(screen.getByLabelText("Your share of accounts"), { target: { value: "" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save in the plan I'm viewing" }));
    await vi.waitFor(() => expect(onsaved).toHaveBeenCalled());
    expect(await screen.findByRole("button", { name: "Take it out of this plan" })).toBeTruthy();
  });
});
