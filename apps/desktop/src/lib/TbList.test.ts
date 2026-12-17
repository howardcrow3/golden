import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet, type Component } from "svelte";
import List from "../turtlebox/TbList.svelte";
import type { Column } from "../turtlebox/tb-list";

afterEach(cleanup);
// The component is generic over the row type; tests pass plain objects.
const TbList = List as unknown as Component<Record<string, unknown>>;

type Row = { id: number; payee: string; amount: number; cat: string | null };
const rows: Row[] = [
  { id: 1, payee: "Safeway", amount: -4520, cat: "Groceries" },
  { id: 2, payee: "Payroll", amount: 500000, cat: "Salary" },
  { id: 3, payee: "Shell", amount: -3800, cat: null },
];
const columns: Column<Row>[] = [
  { id: "payee", label: "Payee" },
  { id: "amount", label: "Amount", align: "right", format: (v: number) => (v / 100).toFixed(2) },
  { id: "cat", label: "Category" },
];
const base = { rows, columns, label: "Transactions", noun: "transaction" };
const bodyRows = () => within(screen.getByRole("grid")).getAllByRole("row").slice(1);
const names = () => bodyRows().map((r) => r.querySelector("td")?.textContent?.trim());

describe("TbList", () => {
  it("draws a header and one row per item, with a count", () => {
    render(TbList, base);
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent?.trim())).toEqual(["Payee", "Amount", "Category"]);
    expect(names()).toEqual(["Safeway", "Payroll", "Shell"]);
    expect(screen.getByRole("status").textContent).toBe("3 transactions");
    expect(screen.getByText("-45.20")).toBeTruthy();
  });

  it("keeps the header and explains an empty list", () => {
    render(TbList, { ...base, rows: [], emptyTitle: "No transactions yet", emptyBody: "Import a statement to start." });
    expect(screen.getAllByRole("columnheader")).toHaveLength(3);
    expect(screen.getByText("No transactions yet")).toBeTruthy();
    expect(screen.getByText("Import a statement to start.")).toBeTruthy();
  });

  it("says when a search hides everything and clears it", async () => {
    render(TbList, { ...base, query: "zzz" });
    expect(screen.getAllByRole("columnheader")).toHaveLength(3);
    expect(screen.getByText("Nothing matches")).toBeTruthy();
    expect(screen.getByText("No transactions match “zzz”.")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(names()).toHaveLength(3);
  });

  it("offers Clear filters when the app's filter hides everything", async () => {
    const onclearfilters = vi.fn();
    render(TbList, { ...base, filter: () => false, onclearfilters });
    expect(screen.getByText("The filters hide all 3 transactions.")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(onclearfilters).toHaveBeenCalled();
  });

  it("shows skeleton rows while loading and an error with Try again", async () => {
    const { unmount } = render(TbList, { ...base, rows: [], loading: true });
    expect(screen.getByRole("status").textContent).toBe("Loading…");
    expect(document.querySelectorAll(".tb-list-skel")).toHaveLength(6);
    unmount();
    const onretry = vi.fn();
    render(TbList, { ...base, error: "Disk full", onretry });
    expect(screen.getByRole("alert").textContent).toContain("Disk full");
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onretry).toHaveBeenCalled();
  });

  it("searches as you type, with -word to leave out", async () => {
    render(TbList, base);
    const box = screen.getByRole("searchbox", { name: "Search Transactions" });
    await fireEvent.input(box, { target: { value: "e -shell" } });
    expect(names()).toEqual(["Safeway"]);
    expect(screen.getByRole("status").textContent).toBe("1 of 3 transactions");
    await fireEvent.keyDown(box, { key: "Escape" });
    expect(names()).toHaveLength(3);
  });

  it("sorts by a header: numbers high first, then low, then back", async () => {
    render(TbList, base);
    const amount = screen.getByRole("button", { name: "Amount" });
    await fireEvent.click(amount);
    expect(names()).toEqual(["Payroll", "Shell", "Safeway"]);
    expect(screen.getAllByRole("columnheader")[1].getAttribute("aria-sort")).toBe("descending");
    await fireEvent.click(amount);
    expect(names()).toEqual(["Safeway", "Shell", "Payroll"]);
    await fireEvent.click(amount);
    expect(names()).toEqual(["Safeway", "Payroll", "Shell"]);
    expect(screen.getAllByRole("columnheader")[1].getAttribute("aria-sort")).toBe("none");
  });

  it("selects with checkboxes, shift-click ranges and select all, with a bulk bar", async () => {
    const bulk = createRawSnippet((keys: () => (string | number)[]) => ({ render: () => `<span data-testid="bulk-keys">${keys().join(",")}</span>` }));
    render(TbList, { ...base, selectable: true, bulk });
    await fireEvent.click(screen.getByRole("checkbox", { name: "Select Safeway" }));
    expect(screen.getByRole("region", { name: "Selected transactions" }).textContent).toContain("1 selected");
    await fireEvent.click(screen.getByRole("checkbox", { name: "Select Shell" }), { shiftKey: true });
    expect(bodyRows().map((r) => r.getAttribute("aria-selected"))).toEqual(["true", "true", "true"]);
    expect(screen.getByRole("region", { name: "Selected transactions" }).textContent).toContain("3 selected");
    expect(screen.getByTestId("bulk-keys")).toBeTruthy();
    const all = screen.getByRole("checkbox", { name: "Select all shown transactions" }) as HTMLInputElement;
    expect(all.checked).toBe(true);
    await fireEvent.click(all);
    expect(screen.queryByRole("region", { name: "Selected transactions" })).toBeNull();
    await fireEvent.click(screen.getByRole("checkbox", { name: "Select Payroll" }));
    expect(all.indeterminate).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(bodyRows().every((r) => r.getAttribute("aria-selected") === "false")).toBe(true);
  });

  it("moves with j and k, selects with x and opens with Enter", async () => {
    const onopen = vi.fn();
    render(TbList, { ...base, selectable: true, onopen });
    const first = bodyRows()[0];
    expect(first.tabIndex).toBe(0);
    expect(bodyRows()[1].tabIndex).toBe(-1);
    first.focus();
    await fireEvent.keyDown(first, { key: "j" });
    expect(document.activeElement).toBe(bodyRows()[1]);
    await fireEvent.keyDown(bodyRows()[1], { key: "x" });
    expect(bodyRows()[1].getAttribute("aria-selected")).toBe("true");
    await fireEvent.keyDown(bodyRows()[1], { key: "ArrowDown", shiftKey: true });
    expect(bodyRows()[2].getAttribute("aria-selected")).toBe("true");
    await fireEvent.keyDown(bodyRows()[2], { key: "Escape" });
    expect(bodyRows().every((r) => r.getAttribute("aria-selected") === "false")).toBe(true);
    await fireEvent.keyDown(bodyRows()[2], { key: "k" });
    await fireEvent.keyDown(bodyRows()[1], { key: "Enter" });
    expect(onopen).toHaveBeenCalledWith(rows[1]);
    await fireEvent.keyDown(bodyRows()[1], { key: "a", metaKey: true });
    expect(bodyRows().every((r) => r.getAttribute("aria-selected") === "true")).toBe(true);
  });

  it("opens a row in the detail panel and closes it", async () => {
    const detail = createRawSnippet((row: () => Row) => ({ render: () => `<p>Paid to ${row().payee}</p>` }));
    render(TbList, { ...base, detail, detailTitle: (r: Row) => r.payee });
    await fireEvent.click(screen.getByText("Shell"));
    expect(screen.getByRole("complementary", { name: "Shell" }).textContent).toContain("Paid to Shell");
    expect(bodyRows()[2].getAttribute("data-open")).toBe("true");
    await fireEvent.keyDown(bodyRows()[2], { key: "k" });
    expect(screen.getByRole("complementary", { name: "Payroll" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Close details" }));
    expect(screen.queryByRole("complementary")).toBeNull();
  });

  it("edits a cell in place: change commits, Escape puts it back", async () => {
    const onedit = vi.fn();
    const cols: Column<Row>[] = [columns[0], { id: "cat", label: "Category", edit: { kind: "combo", options: ["Groceries", "Gas"], placeholder: "Choose…" } }];
    render(TbList, { ...base, columns: cols, onedit });
    const box = screen.getByRole("combobox", { name: "Category for Shell" }) as HTMLInputElement;
    expect(box.placeholder).toBe("Choose…");
    await fireEvent.change(box, { target: { value: "Gas" } });
    expect(onedit).toHaveBeenCalledWith(rows[2], cols[1], "Gas");
    const other = screen.getByRole("combobox", { name: "Category for Safeway" }) as HTMLInputElement;
    other.value = "Oops";
    await fireEvent.keyDown(other, { key: "Escape" });
    expect(other.value).toBe("Groceries");
    expect(document.querySelectorAll("datalist option")).toHaveLength(2);
  });

  it("draws custom cells and row actions from snippets", () => {
    const cell = createRawSnippet((row: () => Row) => ({ render: () => `<b>${row().payee.toUpperCase()}</b>` }));
    const actions = createRawSnippet((row: () => Row) => ({ render: () => `<button>Delete ${row().payee}</button>` }));
    render(TbList, { ...base, columns: [{ id: "payee", label: "Payee", cell }], actions });
    expect(screen.getByText("SAFEWAY").tagName).toBe("B");
    expect(screen.getByRole("button", { name: "Delete Shell" })).toBeTruthy();
  });

  it("draws only the rows in view for a long list", () => {
    const many = Array.from({ length: 5000 }, (_, i) => ({ id: i, payee: `Shop ${i}`, amount: i, cat: null }));
    render(TbList, { ...base, rows: many });
    const drawn = document.querySelectorAll(".tb-list-row").length;
    expect(drawn).toBeGreaterThan(0);
    expect(drawn).toBeLessThan(100);
    expect(screen.getByRole("grid").getAttribute("aria-rowcount")).toBe("5001");
    expect(screen.getByRole("status").textContent).toBe("5,000 transactions");
  });

  it("forgets selected rows that are gone after a reload", async () => {
    const r = render(TbList, { ...base, selectable: true });
    await fireEvent.click(screen.getByRole("checkbox", { name: "Select Shell" }));
    await r.rerender({ ...base, selectable: true, rows: rows.slice(0, 2) });
    expect(screen.queryByRole("region", { name: "Selected transactions" })).toBeNull();
  });

  it("uses the app's own search when given match", () => {
    render(TbList, { ...base, query: "pay", match: (r: Row, q: string) => r.cat === "Salary" && q === "pay" });
    expect(names()).toEqual(["Payroll"]);
    expect(screen.getByRole("status").textContent).toBe("1 of 3 transactions");
  });

  it("switches density", () => {
    render(TbList, { ...base, density: "comfortable" });
    expect(document.querySelector(".tb-list")?.getAttribute("data-density")).toBe("comfortable");
  });
});

describe("TbList grouping", () => {
  type Day = { id: number; day: string; payee: string; amount: number };
  const days: Day[] = [
    { id: 1, day: "2026-12-16", payee: "Whole Foods", amount: -8634 },
    { id: 2, day: "2026-12-16", payee: "Blue Bottle", amount: -645 },
    { id: 3, day: "2026-12-15", payee: "Payroll", amount: 412500 },
  ];
  const cols: Column<Day>[] = [{ id: "day", label: "Date", kind: "date" }, { id: "payee", label: "Payee" }, { id: "amount", label: "Amount" }];
  const group = { by: (r: Day) => r.day, label: (k: string) => `Day ${k}`, total: (_k: string, rs: Day[]) => String(rs.reduce((s, r) => s + r.amount, 0)), sortBy: "day" };
  const heads = () => [...document.querySelectorAll(".tb-list-group")].map((h) => h.textContent?.replace(/\s+/g, " ").trim());

  it("puts a header with a total above each day", () => {
    render(TbList, { rows: days, columns: cols, label: "Transactions", group });
    expect(heads()).toEqual(["Day 2026-12-16-9279", "Day 2026-12-15412500"]);
    expect(document.querySelector(".tb-list-group th")?.getAttribute("scope")).toBe("rowgroup");
  });

  it("lines the total up under a chosen column", () => {
    render(TbList, { rows: days, columns: cols, label: "Transactions", group: { ...group, totalColumn: "amount" } });
    const cells = [...document.querySelectorAll(".tb-list-group")][0].children;
    expect(cells[0].getAttribute("colspan")).toBe("2");
    expect(cells[1].textContent).toBe("-9279");
  });

  it("keeps groups when sorted by date and goes flat when sorted by anything else", async () => {
    render(TbList, { rows: days, columns: cols, label: "Transactions", group, sort: { by: "day", dir: "asc" } });
    expect(heads()[0]).toMatch(/^Day 2026-12-15/);
    cleanup();
    render(TbList, { rows: days, columns: cols, label: "Transactions", group, sort: { by: "payee", dir: "asc" } });
    expect(heads()).toEqual([]);
  });

  it("groups only what the search leaves", async () => {
    render(TbList, { rows: days, columns: cols, label: "Transactions", group, query: "payroll" });
    expect(heads()).toEqual(["Day 2026-12-15412500"]);
  });
});
