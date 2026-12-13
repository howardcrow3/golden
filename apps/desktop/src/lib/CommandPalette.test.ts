import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import CommandPalette from "./CommandPalette.svelte";

afterEach(cleanup);

const props = (onrun = vi.fn(), onclose = vi.fn()) => ({
  invoke: async (c: string) => (c === "transactions" ? [{ id: 1, day: "2026-12-01", payee: "Safeway", merchant: null, memo: "", amountCents: -4250, category: "Groceries", account: "Checking", hidden: false, splits: [] }] : undefined),
  pages: ["Overview", "Transactions"],
  settings: ["Backups"],
  actions: [{ id: "backup", label: "Back up now" }],
  onrun,
  onclose,
});

describe("CommandPalette", () => {
  it("runs the highlighted command with Enter and moves with the arrow keys", async () => {
    const p = props();
    render(CommandPalette, { props: p });
    const input = screen.getByLabelText("Search commands");
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(p.onrun).toHaveBeenCalledWith({ kind: "page", label: "Go to Transactions", page: "Transactions" });
    expect(p.onclose).toHaveBeenCalled();
  });

  it("finds a payee and sends other text to Ask; Escape closes", async () => {
    const p = props();
    render(CommandPalette, { props: p });
    const input = screen.getByLabelText("Search commands");
    await fireEvent.input(input, { target: { value: "safe" } });
    expect(await screen.findByText("Safeway")).toBeTruthy();
    await fireEvent.click(screen.getByText("Ask: “safe”"));
    expect(p.onrun).toHaveBeenCalledWith({ kind: "ask", label: "Ask: “safe”", text: "safe" });
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(p.onclose).toHaveBeenCalledTimes(2);
  });
});
