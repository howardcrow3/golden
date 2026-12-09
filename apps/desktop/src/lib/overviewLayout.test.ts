import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { CARDS, loadLayout, move, saveLayout, toggle } from "./overviewLayout";
import Overview from "./Overview.svelte";

beforeEach(() => localStorage.clear());
afterEach(cleanup);

describe("overview layout", () => {
  it("starts with every card in the default order", () => {
    const l = loadLayout();
    expect(l.order).toEqual(CARDS.map((c) => c.key));
    expect(l.hidden).toEqual([]);
  });
  it("moves, hides and keeps new cards at the end", () => {
    let l = move(loadLayout(), "budgets", -1);
    expect(l.order.indexOf("budgets")).toBe(CARDS.length - 3);
    expect(move(l, l.order[0], -1)).toBe(l);
    l = toggle(l, "debts");
    saveLayout({ order: ["goals", "gone"], hidden: ["debts", "gone"] });
    const back = loadLayout();
    expect(back.order[0]).toBe("goals");
    expect(back.order.length).toBe(CARDS.length);
    expect(back.hidden).toEqual(["debts"]);
    expect(toggle(back, "debts").hidden).toEqual([]);
  });
  it("lets you hide a card from the Overview", async () => {
    render(Overview, { invoke: vi.fn(async () => undefined) });
    await fireEvent.click(screen.getByText("Choose and order cards"));
    await fireEvent.click(screen.getByLabelText("Show Debts"));
    expect(loadLayout().hidden).toEqual(["debts"]);
    await fireEvent.click(screen.getByLabelText("Move Goals up"));
    const l = loadLayout();
    expect(l.order.indexOf("goals")).toBeLessThan(l.order.indexOf("watch"));
  });
});
