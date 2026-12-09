import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { loadFocus, orderExamples, saveFocus } from "./focus";
import Overview from "./Overview.svelte";

beforeEach(() => localStorage.clear());
afterEach(cleanup);

describe("focus question", () => {
  it("is kept and only known answers load", () => {
    expect(loadFocus()).toBe("");
    saveFocus("retire");
    expect(loadFocus()).toBe("retire");
    localStorage.setItem("golden.focus", "nonsense");
    expect(loadFocus()).toBe("");
  });
  it("puts the matching Ask question first", () => {
    expect(orderExamples(["A", "How much did I spend last month?"], "spending")).toEqual(["How much did I spend last month?", "A"]);
    expect(orderExamples(["A"], "")).toEqual(["A"]);
    expect(orderExamples(["A"], "retire")[0]).toBe("Is my plan complete?");
  });
  it("leads the Overview with the person's question", async () => {
    saveFocus("tax");
    const onnavigate = vi.fn();
    render(Overview, { onnavigate, invoke: vi.fn(async () => undefined) });
    const card = await screen.findByTestId("focus-card");
    expect(card.textContent).toContain("How can I pay less tax?");
    await fireEvent.click(screen.getByText("Open Tax estimate"));
    expect(onnavigate).toHaveBeenCalledWith("Tax estimate");
    await fireEvent.click(screen.getByText("Hide"));
    expect(screen.queryByTestId("focus-card")).toBeNull();
    expect(loadFocus()).toBe("");
  });
});
