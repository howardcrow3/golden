import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import StatementCorrections from "./StatementCorrections.svelte";

afterEach(cleanup);

describe("Statement corrections", () => {
  it("lists what was learned from fixes and forgets one", async () => {
    let list = [{ last4: "2300", company: "Fidelity" }, { last4: "4821", company: "Northwind Bank" }];
    const calls: [string, unknown][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "statement_corrections") return list;
      if (cmd === "forget_statement_correction") {
        list = list.filter((c) => c.last4 !== args!.last4);
        return true;
      }
      return null;
    };
    render(StatementCorrections, { invoke });
    const rows = await screen.findAllByTestId("correction");
    expect(rows.map((r) => r.textContent)).toEqual([
      expect.stringContaining("Account ending 4821 is Northwind Bank"),
      expect.stringContaining("Account ending 2300 is Fidelity"),
    ]);
    await fireEvent.click(screen.getByLabelText("Forget the correction for the account ending 2300"));
    expect(calls).toContainEqual(["forget_statement_correction", { last4: "2300" }]);
    await waitFor(() => expect(screen.queryByText(/Account ending 2300/)).toBeNull());
    expect(screen.getByText(/Account ending 4821/)).toBeTruthy();
  });

  it("says when there are none", async () => {
    render(StatementCorrections, { invoke: async () => [] });
    expect(await screen.findByTestId("no-corrections")).toBeTruthy();
  });
});
