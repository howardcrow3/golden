import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import PastBalances from "./PastBalances.svelte";
import { historyCsv } from "./netWorthCsv";

describe("PastBalances", () => {
  afterEach(cleanup);

  it("adds pasted months, reports unreadable lines and lists what is recorded", async () => {
    let stored: { month: string; netWorthCents: number }[] = [];
    const calls: string[] = [];
    let changed = 0;
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push(cmd);
      if (cmd === "past_balances") return stored;
      if (cmd === "net_worth_history") return [{ month: "2019-06", netWorthCents: 0 }, { month: "2019-07", netWorthCents: 15_000_000, recorded: true }, { month: "2019-08", netWorthCents: 15_500_000 }];
      if (cmd === "import_past_balances") {
        expect(args).toEqual({ text: "2019-07, 150000\nnope" });
        stored = [{ month: "2019-07", netWorthCents: 15_000_000 }];
        return { added: 1, replaced: 0, problems: ["Line 2: no month found in \"nope\"."], entries: stored };
      }
      if (cmd === "remove_past_balance") { stored = []; return stored; }
      return null;
    };
    render(PastBalances, { invoke, onchange: () => changed++ });
    await fireEvent.input(screen.getByLabelText("Past net worth to add"), { target: { value: "2019-07, 150000\nnope" } });
    await fireEvent.click(screen.getByText("Add these months"));
    await waitFor(() => screen.getByTestId("pb-result"));
    expect(screen.getByTestId("pb-result").textContent).toContain("Added 1 month");
    expect(screen.getByTestId("pb-problems").textContent).toContain("Line 2");
    expect(screen.getByTestId("pb-list").textContent).toContain("$150,000");
    await waitFor(() => expect(changed).toBe(1));
    await fireEvent.click(screen.getByLabelText("Remove 2019-07"));
    await waitFor(() => expect(screen.queryByTestId("pb-list")).toBeNull());
    expect(calls).toContain("remove_past_balance");
  });

  it("writes the history as CSV with where each month came from", () => {
    expect(historyCsv([{ month: "2019-07", netWorthCents: 15_000_050, recorded: true }, { month: "2019-08", netWorthCents: -100 }])).toBe(
      "Month,Net worth ($),Source\n2019-07,150000.50,recorded\n2019-08,-1.00,from statements",
    );
  });
});
