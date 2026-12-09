import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import NeedsWants from "./NeedsWants.svelte";

afterEach(cleanup);

const data = {
  months: 6,
  needsCents: 2_280_000,
  wantsCents: 120_000,
  rows: [
    { category: "Rent", annualCents: 1_800_000, need: true, guessed: true },
    { category: "Dining out", annualCents: 120_000, need: false, guessed: true },
  ],
};

describe("NeedsWants", () => {
  it("shows the split and offers the needs as the floor", async () => {
    const onuse = vi.fn();
    render(NeedsWants, { day: "2026-12-09", invoke: vi.fn(async () => data), onuse });
    const box = await screen.findByTestId("needs-wants");
    expect(box.textContent).toContain("$22,800");
    expect(box.textContent).toContain("$1,200");
    await fireEvent.click(screen.getByText("Never cut below my needs"));
    expect(onuse).toHaveBeenCalledWith(2_280_000);
  });

  it("flips a category and reloads", async () => {
    const invoke = vi.fn(async (cmd: string, _a?: Record<string, unknown>) => (cmd === "needs_wants" ? data : undefined));
    render(NeedsWants, { day: "2026-12-09", invoke });
    await fireEvent.click(await screen.findByText("Change which are needs"));
    await fireEvent.click(screen.getByLabelText("Dining out is a need"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_category_need", { category: "Dining out", need: true }));
    await waitFor(() => expect(invoke.mock.calls.filter(([c]) => c === "needs_wants").length).toBe(2));
  });

  it("shows nothing without history", async () => {
    render(NeedsWants, { day: "2026-12-09", invoke: vi.fn(async () => ({ months: 0, needsCents: 0, wantsCents: 0, rows: [] })) });
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByTestId("needs-wants")).toBeNull();
  });
});
