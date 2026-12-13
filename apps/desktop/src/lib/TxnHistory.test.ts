import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import TxnHistory from "./TxnHistory.svelte";

afterEach(cleanup);

describe("TxnHistory", () => {
  it("lists changes with who made them and undoes one", async () => {
    let rows = [
      { id: 3, at: "2026-12-14 09:00:00", what: "Category: Dining → Coffee", who: "You", canUndo: true },
      { id: 2, at: "2026-12-14 08:00:00", what: "Category: no category → Dining", who: "A rule", canUndo: false },
      { id: 1, at: "2026-12-13 08:00:00", what: "Added from a statement", who: "Statement import", canUndo: false },
    ];
    const calls: [string, unknown][] = [];
    let changed = 0;
    const invoke = async (c: string, a?: unknown) => {
      calls.push([c, a]);
      if (c === "transaction_history") return rows;
      if (c === "undo_history") rows = [{ id: 4, at: "2026-12-14 10:00:00", what: "Category: Coffee → Dining", who: "You", canUndo: true }, ...rows.map((r) => ({ ...r, canUndo: false }))];
    };
    render(TxnHistory, { props: { invoke, id: 7, label: "Corner Cafe on 2026-12-01", onchange: () => changed++, onclose: () => {} } });
    expect(await screen.findByText(/A rule/)).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /^Undo/ })).toHaveLength(1);
    await fireEvent.click(screen.getByRole("button", { name: "Undo: Category: Dining → Coffee" }));
    expect(calls).toContainEqual(["undo_history", { entry: 3 }]);
    expect(await screen.findByText(/Coffee → Dining/)).toBeTruthy();
    expect(changed).toBe(1);
  });
});
