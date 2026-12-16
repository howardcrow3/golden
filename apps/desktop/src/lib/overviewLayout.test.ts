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
    let l = move(loadLayout(), "next", -1);
    expect(l.order.indexOf("next")).toBe(CARDS.length - 2);
    expect(move(l, l.order[0], -1)).toBe(l);
    l = toggle(l, "safe");
    saveLayout({ order: ["close", "gone"], hidden: ["safe", "gone"] });
    const back = loadLayout();
    expect(back.order[0]).toBe("close");
    expect(back.order.length).toBe(CARDS.length);
    expect(back.hidden).toEqual(["safe"]);
    expect(toggle(back, "safe").hidden).toEqual([]);
  });
  it("lets you hide a card from the Overview", async () => {
    render(Overview, { invoke: vi.fn(async () => undefined) });
    await fireEvent.click(screen.getByText("Choose and order cards"));
    await fireEvent.click(screen.getByLabelText("Show Safe to spend"));
    expect(loadLayout().hidden).toEqual(["safe"]);
    await fireEvent.click(screen.getByLabelText("Move Next weeks up"));
    const l = loadLayout();
    expect(l.order.indexOf("next")).toBeLessThan(l.order.indexOf("safe"));
  });
});
