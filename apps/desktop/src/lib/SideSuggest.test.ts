import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import SideSuggest from "./SideSuggest.svelte";

afterEach(cleanup);

const items = [
  { id: 4, day: "2026-11-15", payee: "ADOBE CREATIVE CLOUD", amountCents: -5999, account: "Checking", reason: "You filed this merchant as Business before." },
  { id: 5, day: "2026-11-16", payee: "STAPLES 0042", amountCents: -3120, account: "Checking", reason: "Office supplies is usually a business cost." },
];

describe("Business suggestions", () => {
  it("shows nothing when there is nothing to ask", async () => {
    const invoke = vi.fn(async () => []);
    render(SideSuggest, { invoke });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("side_suggestions"));
    expect(screen.queryByRole("region", { name: "Business suggestions" })).toBeNull();
  });

  it("files a yes as Business and a no as Personal, and drops each once answered", async () => {
    let done = 0;
    // Answered lines stop being suggested, as in the app (the list reloads after each answer).
    const answered = new Set<number>();
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "set_txn_side") answered.add(args!.id as number);
      return cmd === "side_suggestions" ? items.filter((x) => !answered.has(x.id)) : 0;
    });
    render(SideSuggest, { invoke, ondone: () => done++ });
    expect((await screen.findAllByTestId("side-suggestion")).length).toBe(2);
    expect(screen.getByText(/filed this merchant as Business/)).toBeTruthy();
    await fireEvent.click(screen.getByLabelText("Business: ADOBE CREATIVE CLOUD on 2026-11-15"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_side", { id: 4, side: "business", remember: false }));
    await fireEvent.click(screen.getByLabelText("Personal: STAPLES 0042 on 2026-11-16"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_side", { id: 5, side: "personal", remember: false }));
    await waitFor(() => expect(screen.queryAllByTestId("side-suggestion").length).toBe(0));
    expect(done).toBe(2);
  });

  it("shows an error and keeps the line", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "side_suggestions") return items.slice(0, 1);
      throw new Error("November 2026 is closed.");
    });
    render(SideSuggest, { invoke });
    await fireEvent.click(await screen.findByLabelText("Business: ADOBE CREATIVE CLOUD on 2026-11-15"));
    expect((await screen.findByRole("alert")).textContent).toMatch(/closed/);
    expect(screen.getAllByTestId("side-suggestion").length).toBe(1);
  });
});
