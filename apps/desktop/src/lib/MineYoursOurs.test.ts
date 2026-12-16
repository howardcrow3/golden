import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import MineYoursOurs from "./MineYoursOurs.svelte";

afterEach(cleanup);

const owner = (id: string, label: string, extra = {}) => ({
  id,
  label,
  incomeCents: 0,
  spendingCents: 0,
  holdsCents: 0,
  owesCents: 0,
  byCategory: {},
  budgets: [],
  ...extra,
});

const today = new Date(Date.UTC(2026, 11, 16, 12));

describe("MineYoursOurs", () => {
  it("shows each partner and joint, and adds a partner's own budget", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "mine_yours_ours")
        return {
          from: "2026-12-01",
          to: "2026-12-16",
          months: 1,
          owners: [
            owner("a1", "Ana", { spendingCents: 5000, byCategory: { Books: 5000 }, budgets: [{ category: "Books", budgetCents: 4000, monthlyCents: 4000, spentCents: 5000 }] }),
            owner("b2", "Ben"),
            owner("joint", "Joint", { incomeCents: 500000 }),
          ],
        };
      return null;
    });
    render(MineYoursOurs, { invoke, today });
    const ana = await screen.findByTestId("owner-a1");
    expect(ana.textContent).toContain("Books: $50.00 of $40.00");
    expect(invoke).toHaveBeenCalledWith("mine_yours_ours", { from: "2026-12-01", to: "2026-12-16" });
    await fireEvent.click(screen.getByRole("button", { name: "Add a budget for Ben" }));
    await fireEvent.input(screen.getByLabelText("Category"), { target: { value: "Golf" } });
    await fireEvent.input(screen.getByLabelText("Monthly amount"), { target: { value: "$75" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(invoke).toHaveBeenCalledWith("set_owner_budget", { owner: "b2", category: "Golf", monthlyCents: 7500 });
    await fireEvent.change(screen.getByLabelText("Period"), { target: { value: "last" } });
    expect(invoke).toHaveBeenCalledWith("mine_yours_ours", { from: "2026-11-01", to: "2026-11-30" });
  });

  it("stays hidden for a single person", async () => {
    const invoke = vi.fn(async () => ({ from: "", to: "", months: 1, owners: [owner("a1", "Ana"), owner("joint", "Joint")] }));
    render(MineYoursOurs, { invoke, today });
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByTestId("mine-yours-ours")).toBeNull();
  });
});
