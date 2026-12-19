import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import CategoryPick from "./CategoryPick.svelte";
import { pickerField } from "./pickCategory.test-helper";

const list = [
  { name: "Food", kind: "expense", lines: 0, hidden: false, group: null, parent: null, children: ["Groceries", "Dining out"], locked: false },
  { name: "Groceries", kind: "expense", lines: 3, hidden: false, group: "Food", parent: "Food", children: [], locked: false },
  { name: "Dining out", kind: "expense", lines: 1, hidden: false, group: "Food", parent: "Food", children: [], locked: false },
  { name: "Home", kind: "expense", lines: 0, hidden: false, group: null, parent: null, children: ["Mortgage"], locked: false },
  { name: "Mortgage", kind: "expense", lines: 2, hidden: false, group: "Home", parent: "Home", children: [], locked: false },
  { name: "Pay", kind: "income", lines: 0, hidden: false, group: null, parent: null, children: ["Paycheck", "Salary"], locked: false },
  { name: "Paycheck", kind: "income", lines: 0, hidden: false, group: "Pay", parent: "Pay", children: [], locked: false },
  { name: "Salary", kind: "income", lines: 0, hidden: false, group: "Pay", parent: "Pay", children: [], locked: false },
  { name: "Interest", kind: "income", lines: 0, hidden: false, group: null, parent: null, children: [], locked: false },
  { name: "Transfer", kind: "transfer", lines: 0, hidden: false, group: null, parent: null, children: [], locked: true },
  { name: "Old", kind: "expense", lines: 0, hidden: true, group: null, parent: null, children: [], locked: false },
];
const order = ["Food", "Groceries", "Dining out", "Home", "Mortgage", "Pay", "Paycheck", "Salary", "Interest", "Transfer"];

function setup(props: Record<string, unknown> = {}) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    if (cmd === "category_list") return list;
    if (cmd === "category_choices") return order;
    return undefined;
  });
  const onpick = vi.fn();
  render(CategoryPick, { invoke, onpick, label: "Category for Deposit Microsoft", ...props });
  return { calls, onpick, invoke };
}

afterEach(cleanup);

const heads = () => [...document.querySelectorAll(".tb-cpick-head")].map((h) => h.textContent);
const options = () => screen.getAllByRole("option").map((o) => o.textContent?.replace(/\s+/g, " ").trim());
const search = () => screen.getByLabelText("Search category for deposit microsoft") as HTMLInputElement;

describe("category picker", () => {
  it("lists Income first for money in, with Paycheck under Pay, and files it", async () => {
    const { onpick, invoke } = setup({ amountCents: 744018 });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("category_list"));
    await fireEvent.click(pickerField("Category for Deposit Microsoft"));
    expect(heads()).toEqual(["Income", "Transfers", "Spending"]);
    expect(options().slice(0, 4)).toEqual(["Pay", "Paycheck", "Salary", "Interest"]);
    expect(options()).not.toContain("Old");
    expect(screen.getByRole("option", { name: "Paycheck" }).classList.contains("tb-cpick-child")).toBe(true);
    await fireEvent.click(screen.getByRole("option", { name: "Paycheck" }));
    expect(onpick).toHaveBeenCalledWith("Paycheck");
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("lists Spending first for money out and finds by typing, keyboard only", async () => {
    const { onpick } = setup({ amountCents: -4605 });
    await waitFor(() => expect(document.querySelector(".tb-cpick")).toBeTruthy());
    const field = pickerField("Category for Deposit Microsoft");
    await fireEvent.keyDown(field, { key: "m" });
    expect(search().value).toBe("m");
    await fireEvent.input(search(), { target: { value: "mort" } });
    expect(options()).toEqual(["Home", "Mortgage", "Create “mort” in Spending"]);
    expect(screen.getByRole("option", { selected: true }).textContent?.trim()).toBe("Mortgage");
    await fireEvent.keyDown(search(), { key: "ArrowDown" });
    expect(screen.getByRole("option", { selected: true }).textContent?.trim()).toContain("Create");
    await fireEvent.keyDown(search(), { key: "ArrowUp" });
    await fireEvent.keyDown(search(), { key: "Enter" });
    expect(onpick).toHaveBeenCalledWith("Mortgage");
  });

  it("creates a category inline, as a subcategory with Parent > Name", async () => {
    const { onpick, calls } = setup({ amountCents: 5000 });
    await waitFor(() => expect(calls.some(([c]) => c === "category_list")).toBe(true));
    await fireEvent.click(pickerField("Category for Deposit Microsoft"));
    await fireEvent.input(search(), { target: { value: "Pay > Tips" } });
    await fireEvent.click(screen.getByRole("option", { name: /Create “Tips” under Pay/ }));
    await waitFor(() => expect(onpick).toHaveBeenCalledWith("Tips"));
    expect(calls.find(([c]) => c === "add_category")![1]).toEqual({ name: "Tips", kind: "income", group: "Pay" });
  });

  it("remembers recent picks and shows them first next time", async () => {
    setup({ amountCents: -100 });
    await waitFor(() => expect(document.querySelector(".tb-cpick")).toBeTruthy());
    const field = pickerField("Category for Deposit Microsoft");
    await fireEvent.click(field);
    await fireEvent.click(await screen.findByRole("option", { name: "Dining out" }));
    await fireEvent.click(field);
    expect(heads()[0]).toBe("Recent");
    expect(options()[0]).toMatch(/^Dining out/);
    await fireEvent.keyDown(search(), { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(document.activeElement).toBe(field);
  });

  it("closes when you click elsewhere and shows the chosen value", async () => {
    setup({ value: "Groceries" });
    const field = pickerField("Category for Deposit Microsoft");
    expect(field.textContent?.trim()).toBe("Groceries");
    await fireEvent.click(field);
    expect(screen.getByRole("option", { selected: true }).textContent?.trim()).toBe("Groceries");
    await fireEvent.pointerDown(document.body);
    expect(screen.queryByRole("listbox")).toBeNull();
  });
});
