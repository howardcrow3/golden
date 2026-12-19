import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import Transactions from "./Transactions.svelte";

afterEach(cleanup);
beforeEach(() => {
  try { localStorage.clear(); } catch { /* ignore */ }
});

const row = { id: 7, day: "2026-10-06", payee: "Corner Cafe", memo: "", amountCents: -1050, category: "Food", account: "Checking", note: "", tags: [] as string[], splits: [] as { category: string; cents: number }[] };

function mock(rows: unknown[]) {
  return vi.fn(async (cmd: string) => (cmd === "transactions" ? rows : cmd === "category_choices" ? ["Food"] : undefined));
}

describe("Transactions notes and tags", () => {
  it("saves a note and tags on a line", async () => {
    const invoke = mock([row]);
    render(Transactions, { invoke });
    const note = await screen.findByLabelText("Note for Corner Cafe on 2026-10-06");
    await fireEvent.change(note, { target: { value: "lunch" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_note_tags", { id: 7, note: "lunch", tags: "" }));
  });

  it("saves tags and keeps the existing note", async () => {
    const invoke = mock([{ ...row, note: "lunch", tags: ["work"] }]);
    render(Transactions, { invoke });
    const tags = await screen.findByLabelText("Tags for Corner Cafe on 2026-10-06");
    await fireEvent.change(tags, { target: { value: "work, trip" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_note_tags", { id: 7, note: "lunch", tags: "work, trip" }));
  });

  it("deletes a line to Recently deleted and can undo it", async () => {
    let rows = [row];
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "transactions") return rows;
      if (cmd === "category_choices") return ["Food"];
      if (cmd === "delete_transactions") rows = [];
      if (cmd === "restore_transaction") rows = [row];
    });
    render(Transactions, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Delete Corner Cafe on 2026-10-06" }));
    expect(invoke).toHaveBeenCalledWith("delete_transactions", { ids: [7] });
    expect((await screen.findByRole("status")).textContent).toContain("Recently deleted for 30 days");
    await fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(invoke).toHaveBeenCalledWith("restore_transaction", { id: 7 });
    await screen.findByLabelText("Note for Corner Cafe on 2026-10-06");
  });

  it("shows only one account group's lines", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "transactions") return [row, { ...row, id: 8, payee: "Allowance", account: "Kid savings" }];
      if (cmd === "category_choices") return ["Food"];
      if (cmd === "accounts") return [{ id: 1, name: "Checking", group: null }, { id: 2, name: "Kid savings", group: "Kids" }];
    });
    render(Transactions, { invoke });
    const pick = await screen.findByLabelText("Account");
    await screen.findByLabelText("Note for Allowance on 2026-10-06");
    await screen.findByRole("option", { name: "Kids" });
    await fireEvent.change(pick, { target: { value: "g:Kids" } });
    await waitFor(() => expect(screen.queryByLabelText("Note for Corner Cafe on 2026-10-06")).toBeNull());
    expect(screen.getByLabelText("Note for Allowance on 2026-10-06")).toBeTruthy();
  });

  it("shows only one account's lines", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "transactions") return [row, { ...row, id: 8, payee: "Deposit Microsoft Edipayment", account: "Fidelity Joint brokerage 1464" }];
      if (cmd === "category_choices") return ["Food"];
      if (cmd === "accounts") return [{ id: 1, name: "Checking", group: null }, { id: 2, name: "Fidelity Joint brokerage 1464", group: null }];
    });
    render(Transactions, { invoke });
    const pick = await screen.findByLabelText("Account");
    await screen.findByLabelText("Note for Corner Cafe on 2026-10-06");
    await screen.findByRole("option", { name: "Fidelity Joint brokerage 1464" });
    await fireEvent.change(pick, { target: { value: "a:Fidelity Joint brokerage 1464" } });
    await waitFor(() => expect(screen.queryByLabelText("Note for Corner Cafe on 2026-10-06")).toBeNull());
    expect(screen.getByLabelText("Note for Deposit Microsoft Edipayment on 2026-10-06")).toBeTruthy();
    await fireEvent.change(pick, { target: { value: "" } });
    await screen.findByLabelText("Note for Corner Cafe on 2026-10-06");
  });

  it("saves the current search as a view and opens a saved view", async () => {
    let views: unknown[] = [];
    const invoke = vi.fn(async (cmd: string, a?: Record<string, unknown>) => {
      if (cmd === "transactions") return [row, { ...row, id: 8, payee: "Gas Station" }];
      if (cmd === "category_choices") return ["Food"];
      if (cmd === "saved_views") return views;
      if (cmd === "save_view") return (views = [a?.view]);
    });
    render(Transactions, { invoke, today: new Date(Date.UTC(2026, 11, 14, 12)) });
    await fireEvent.input(await screen.findByLabelText("Search transactions"), { target: { value: "cafe -gas" } });
    await fireEvent.click(screen.getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Keep this view…" }));
    await fireEvent.input(screen.getByLabelText("View name"), { target: { value: "Coffee" } });
    await fireEvent.click(screen.getByRole("button", { name: "Keep view" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("save_view", { view: { name: "Coffee", query: "cafe -gas", onlyUncategorized: false, side: "all", days: 365 } }));
    expect((await screen.findByRole("status")).textContent).toContain("the last 365 days");
    cleanup();
    render(Transactions, { invoke, openView: "Coffee", today: new Date(Date.UTC(2026, 11, 14, 12)) });
    await waitFor(async () => expect(((await screen.findByLabelText("Search transactions")) as HTMLInputElement).value).toBe("cafe -gas"));
  });

  it("opens with a search handed over by the command palette", async () => {
    render(Transactions, { invoke: mock([row, { ...row, id: 8, payee: "Gas Station" }]), search: "corner" });
    expect(((await screen.findByLabelText("Search transactions")) as HTMLInputElement).value).toBe("corner");
    await screen.findByLabelText("Note for Corner Cafe on 2026-10-06");
    expect(screen.queryByLabelText("Note for Gas Station on 2026-10-06")).toBeNull();
  });

  it("finds lines by note or tag in search", async () => {
    render(Transactions, { invoke: mock([{ ...row, note: "birthday", tags: ["trip"] }, { ...row, id: 8, payee: "Gas", note: "", tags: [] }]) });
    const search = await screen.findByLabelText("Search transactions");
    await fireEvent.input(search, { target: { value: "trip" } });
    await waitFor(() => expect(screen.queryByText("Gas")).toBeNull());
    expect(screen.getByText("Corner Cafe")).toBeTruthy();
  });

  it("splits a line across categories and refuses parts that do not add up", async () => {
    const invoke = mock([row]);
    render(Transactions, { invoke });
    await fireEvent.click(await screen.findByLabelText("Split Corner Cafe on 2026-10-06"));
    await screen.findByTestId("split-editor");
    expect(screen.getByTestId("split-left").textContent).toContain("$0.00");
    await fireEvent.input(screen.getByLabelText("Part 1 amount"), { target: { value: "7.50" } });
    await fireEvent.input(screen.getByLabelText("Part 2 category"), { target: { value: "Fun" } });
    await fireEvent.input(screen.getByLabelText("Part 2 amount"), { target: { value: "2" } });
    await fireEvent.click(screen.getByText("Apply split"));
    await screen.findByText("The parts must add up to the full amount.");
    await fireEvent.input(screen.getByLabelText("Part 2 amount"), { target: { value: "3" } });
    await fireEvent.click(screen.getByText("Apply split"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_splits", { id: 7, parts: [{ category: "Food", cents: -750 }, { category: "Fun", cents: -300 }] }),
    );
  });
});

describe("Transactions personal and business sides", () => {
  const biz = { ...row, id: 9, payee: "Adobe", account: "Biz card", side: "business", sideByHand: false };
  const home = { ...row, side: "personal", sideByHand: false };
  function sides(on: boolean) {
    return vi.fn(async (cmd: string) =>
      cmd === "transactions" ? [home, biz] : cmd === "category_choices" ? ["Food"] : cmd === "business_enabled" ? on : undefined,
    );
  }

  it("shows nothing about sides while the business switch is off", async () => {
    render(Transactions, { invoke: sides(false) });
    await screen.findByText("Adobe");
    expect(screen.queryByRole("group", { name: "Side" })).toBeNull();
    expect(screen.queryByTestId("business-tag")).toBeNull();
    expect(screen.queryByLabelText("Side for Adobe on 2026-10-06")).toBeNull();
  });

  it("offers to turn the business split on while it is off, until dismissed", async () => {
    const invoke = sides(false);
    render(Transactions, { invoke });
    await screen.findByTestId("business-hint");
    await fireEvent.click(screen.getByTestId("business-on"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_business_enabled", { on: true }));
    cleanup();
    localStorage.setItem("golden.businessHintDismissed", "1");
    render(Transactions, { invoke: sides(false) });
    await screen.findByText("Adobe");
    expect(screen.queryByTestId("business-hint")).toBeNull();
  });

  it("says when a business category moved the line to Business", async () => {
    const invoke = vi.fn(async (cmd: string) =>
      cmd === "transactions" ? [home] : cmd === "category_choices" ? ["Food", "Supplies"] : cmd === "business_enabled" ? true
        : cmd === "set_category" ? { category: "Supplies", movedToBusiness: true, alsoUpdated: 0, undo: { id: 7, previous: "Food", also: [], rulesBefore: null, sideBefore: "" } } : undefined,
    );
    render(Transactions, { invoke });
    const pick = await screen.findByLabelText("Category for Corner Cafe on 2026-10-06");
    await fireEvent.change(pick, { target: { value: "Supplies" } });
    expect(await screen.findByText(/Filed under Supplies and moved to Business\./)).toBeTruthy();
    expect(screen.queryByTestId("business-hint")).toBeNull();
  });

  it("tags business lines and filters by side", async () => {
    render(Transactions, { invoke: sides(true) });
    await screen.findByText("Adobe");
    expect((await screen.findAllByTestId("business-tag")).length).toBe(1);
    await fireEvent.click(within(screen.getByRole("group", { name: "Side" })).getByText("Business"));
    await waitFor(() => expect(screen.queryByText("Corner Cafe")).toBeNull());
    expect(screen.getByText("Adobe")).toBeTruthy();
    await fireEvent.click(within(screen.getByRole("group", { name: "Side" })).getByText("Personal"));
    await waitFor(() => expect(screen.queryByText("Adobe")).toBeNull());
    expect(screen.getByText("Corner Cafe")).toBeTruthy();
  });

  it("moves one line, puts it back on its account's side, and moves a selection", async () => {
    const invoke = sides(true);
    render(Transactions, { invoke });
    const pick = (await screen.findByLabelText("Side for Corner Cafe on 2026-10-06")) as HTMLSelectElement;
    expect(pick.value).toBe("");
    await fireEvent.change(pick, { target: { value: "business" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_side", { id: 7, side: "business", remember: true }));
    await fireEvent.change(screen.getByLabelText("Side for Corner Cafe on 2026-10-06"), { target: { value: "" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_side", { id: 7, side: "", remember: false }));
    await fireEvent.click(screen.getByLabelText("Select Adobe on 2026-10-06"));
    await fireEvent.click(screen.getByText("Move to Personal"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_side", { id: 9, side: "personal", remember: false }));
    expect((await screen.findByRole("status")).textContent).toMatch(/Moved 1 line to Personal/);
  });
});

describe("Transactions split sides", () => {
  const phone = { ...row, id: 11, payee: "VERIZON WIRELESS", amountCents: -8999, category: "Phone", side: "personal", sideByHand: false };
  function on() {
    return vi.fn(async (cmd: string) =>
      cmd === "transactions" ? [phone] : cmd === "category_choices" ? ["Phone"] : cmd === "business_enabled" ? true : cmd === "set_splits" ? 0 : undefined,
    );
  }

  it("puts a part on the business side and remembers the split for the merchant", async () => {
    const invoke = on();
    render(Transactions, { invoke });
    await screen.findByText("VERIZON WIRELESS");
    await waitFor(() => expect(screen.getByLabelText("Side for VERIZON WIRELESS on 2026-10-06")).toBeTruthy());
    await fireEvent.click(screen.getByLabelText("Split VERIZON WIRELESS on 2026-10-06"));
    await fireEvent.input(screen.getByLabelText("Part 1 amount"), { target: { value: "53.99" } });
    await fireEvent.change(screen.getByLabelText("Part 1 side"), { target: { value: "business" } });
    await fireEvent.input(screen.getByLabelText("Part 2 category"), { target: { value: "Phone" } });
    await fireEvent.input(screen.getByLabelText("Part 2 amount"), { target: { value: "36.00" } });
    await fireEvent.click(screen.getByLabelText("Split VERIZON WIRELESS this way from now on"));
    await fireEvent.click(screen.getByText("Apply split"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_splits", {
        id: 11,
        parts: [{ category: "Phone", cents: -5399, side: "business" }, { category: "Phone", cents: -3600 }],
        remember: true,
      }),
    );
    expect((await screen.findByRole("status")).textContent).toMatch(/split the same way/);
  });

  it("has no side picker on parts while the switch is off", async () => {
    render(Transactions, { invoke: mock([row]) });
    await fireEvent.click(await screen.findByLabelText("Split Corner Cafe on 2026-10-06"));
    await screen.findByTestId("split-editor");
    expect(screen.queryByLabelText("Part 1 side")).toBeNull();
  });
});

describe("Transactions mine, yours and ours", () => {
  const couple = [{ id: "a1", label: "Ana" }, { id: "b2", label: "Ben" }, { id: "joint", label: "Joint" }];
  const line = { ...row, owner: "a1", ownerByHand: false };
  function who(choices: unknown) {
    return vi.fn(async (cmd: string) =>
      cmd === "transactions" ? [line] : cmd === "category_choices" ? ["Food"] : cmd === "owner_choices" ? choices : undefined,
    );
  }

  it("hides the owner column for a one-person household", async () => {
    render(Transactions, { invoke: who([{ id: "a1", label: "Ana" }, { id: "joint", label: "Joint" }]) });
    await screen.findByText("Corner Cafe");
    expect(screen.queryByText("Whose")).toBeNull();
  });

  it("shows whose each line is and lets a line follow someone else or its account", async () => {
    const invoke = who(couple);
    render(Transactions, { invoke });
    const pick = (await screen.findByLabelText("Whose is Corner Cafe on 2026-10-06")) as HTMLSelectElement;
    expect(pick.value).toBe("");
    expect(pick.options[0].textContent).toBe("As its account (Ana)");
    await fireEvent.change(pick, { target: { value: "b2" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_owner", { id: 7, owner: "b2" }));
    await fireEvent.change(screen.getByLabelText("Whose is Corner Cafe on 2026-10-06"), { target: { value: "" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_txn_owner", { id: 7, owner: null }));
  });
});

describe("Transactions private lines", () => {
  it("keeps a line private from a household partner", async () => {
    let rows = [row];
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "transactions") return rows;
      if (cmd === "category_choices") return ["Food"];
      if (cmd === "household_status") return { paired: true, folder: "/f", partners: ["b"], phrase: "x", last: null };
      if (cmd === "set_txn_private") rows = [{ ...row, private: true } as typeof row];
    });
    render(Transactions, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Keep private Corner Cafe on 2026-10-06" }));
    expect(invoke).toHaveBeenCalledWith("set_txn_private", { id: 7, private: true });
    expect(await screen.findByTestId("private-tag")).toBeTruthy();
  });

  it("offers no private button outside a household", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "transactions" ? [row] : cmd === "household_status" ? { paired: false, folder: null, partners: [], phrase: null, last: null } : undefined));
    render(Transactions, { invoke });
    await screen.findByRole("button", { name: "Delete Corner Cafe on 2026-10-06" });
    expect(screen.queryByRole("button", { name: "Keep private Corner Cafe on 2026-10-06" })).toBeNull();
  });
});
