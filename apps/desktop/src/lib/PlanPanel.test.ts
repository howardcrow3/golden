import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import PlanPanel from "./PlanPanel.svelte";
import type { PlanCard } from "./api";

afterEach(cleanup);

function backend(cards: PlanCard[]) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    if (cmd === "plan_cards") return cards;
    if (cmd === "new_plan") {
      const id = 9;
      cards = [...cards.map((c) => ({ ...c, viewing: false })), { id, name: (args as { name: string }).name, updated: "2026-12-16", successRate: 0.7, problem: null, viewing: true }];
      return { id, name: (args as { name: string }).name, changes: [], descriptions: [] };
    }
    return null;
  });
  return { invoke, calls };
}

const base: PlanCard = { id: null, name: "Base plan", updated: "", successRate: 0.78, problem: null, viewing: true };
const early: PlanCard = { id: 2, name: "Retire early", updated: "2026-01-10", successRate: 0.72, problem: null, viewing: false };

describe("PlanPanel", () => {
  it("lists the Base plan and alternates with success rates and dates", async () => {
    const { invoke } = backend([base, early]);
    render(PlanPanel, { invoke });
    expect(await screen.findByRole("button", { name: "Base plan, 78% success" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Retire early, 72% success" })).toBeTruthy();
    expect(screen.getByText("Updated 1/10/26")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Base plan, 78% success" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("switches the viewed plan", async () => {
    const { invoke, calls } = backend([base, early]);
    const onswitch = vi.fn();
    render(PlanPanel, { invoke, onswitch });
    await fireEvent.click(await screen.findByRole("button", { name: "Retire early, 72% success" }));
    expect(calls).toContainEqual(["set_active_plan", { plan: 2 }]);
    expect(onswitch).toHaveBeenCalledWith(expect.objectContaining({ id: 2 }));
    expect(screen.getByRole("button", { name: "Retire early, 72% success" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("starts a new plan by name and views it", async () => {
    const { invoke, calls } = backend([base]);
    const onswitch = vi.fn();
    render(PlanPanel, { invoke, onswitch });
    expect(await screen.findByText(/None yet/)).toBeTruthy();
    expect((screen.getByRole("button", { name: "Compare plans" }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "New plan" }));
    await fireEvent.input(screen.getByLabelText("New plan name"), { target: { value: "Sell the house" } });
    await fireEvent.click(screen.getByRole("button", { name: "Start" }));
    await waitFor(() => expect(onswitch).toHaveBeenCalledWith(expect.objectContaining({ id: 9, name: "Sell the house" })));
    expect(calls).toContainEqual(["new_plan", { name: "Sell the house" }]);
  });

  it("shows why a plan can't run", async () => {
    const { invoke } = backend([base, { ...early, successRate: null, problem: "retirement age is too high" }]);
    render(PlanPanel, { invoke });
    expect(await screen.findByText(/Can't run: retirement age is too high/)).toBeTruthy();
  });
});
