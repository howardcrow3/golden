import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import CategoryEditor from "./CategoryEditor.svelte";

afterEach(cleanup);

function fake() {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const list = [
    { name: "Dining", kind: "expense", lines: 3, hidden: false, group: "Fun", locked: false },
    { name: "Restaurants", kind: "expense", lines: 1, hidden: false, group: null, locked: false },
    { name: "Old stuff", kind: "expense", lines: 0, hidden: true, group: null, locked: false },
    { name: "Transfer", kind: "transfer", lines: 2, hidden: false, group: null, locked: true },
  ];
  const invoke = async (c: string, a?: Record<string, unknown>) => {
    calls.push([c, a]);
    if (c === "category_list") return list;
    if (c === "merge_category") return { moved: 1, rulesRewritten: 2 };
    return undefined;
  };
  return { calls, invoke };
}

describe("CategoryEditor", () => {
  it("lists categories by group, hides hidden ones, and locks Transfer", async () => {
    const { invoke } = fake();
    render(CategoryEditor, { props: { invoke } });
    const rows = await screen.findAllByTestId("category-row");
    expect(rows.map((r) => r.querySelector(".name")?.textContent)).toEqual(["Dining", "Restaurants", "Transfer"]);
    expect(screen.getByText("Fun")).toBeTruthy();
    expect(rows[2].querySelector("button")).toBeNull();
    await fireEvent.click(screen.getByLabelText("Show hidden categories"));
    expect((await screen.findAllByTestId("category-row")).length).toBe(4);
  });

  it("adds and renames", async () => {
    const { calls, invoke } = fake();
    render(CategoryEditor, { props: { invoke } });
    await screen.findAllByTestId("category-row");
    await fireEvent.input(screen.getByLabelText("New category name"), { target: { value: "Pets" } });
    await fireEvent.input(screen.getByLabelText("New category group"), { target: { value: "Home" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await screen.findByText("Added Pets.");
    expect(calls).toContainEqual(["add_category", { name: "Pets", kind: "expense", group: "Home" }]);
    await fireEvent.click(screen.getAllByRole("button", { name: "Rename" })[0]);
    await fireEvent.input(screen.getByLabelText("New name for Dining"), { target: { value: "Eating out" } });
    await fireEvent.keyDown(screen.getByLabelText("New name for Dining"), { key: "Enter" });
    await screen.findByText("Renamed Dining to Eating out.");
    expect(calls).toContainEqual(["rename_category", { old: "Dining", new: "Eating out" }]);
  });

  it("asks about remembered rules each time it merges", async () => {
    const { calls, invoke } = fake();
    render(CategoryEditor, { props: { invoke } });
    await screen.findAllByTestId("category-row");
    await fireEvent.click(screen.getAllByRole("button", { name: "Merge" })[1]);
    await fireEvent.change(screen.getByLabelText("Merge Restaurants into"), { target: { value: "Dining" } });
    await fireEvent.click(screen.getByRole("button", { name: "Merge now" }));
    expect(screen.getByRole("alertdialog").textContent).toContain("Merge Restaurants into Dining");
    expect(calls.some(([c]) => c === "merge_category")).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "Yes, update my rules" }));
    expect((await screen.findByRole("status")).textContent).toContain("1 line moved, 2 remembered rules now file into Dining");
    expect(calls).toContainEqual(["merge_category", { from: "Restaurants", into: "Dining", rewriteRules: true }]);
  });

  it("hides a category", async () => {
    const { calls, invoke } = fake();
    render(CategoryEditor, { props: { invoke } });
    await screen.findAllByTestId("category-row");
    await fireEvent.click(screen.getAllByRole("button", { name: "Hide" })[0]);
    await vi_wait(() => calls.some(([c]) => c === "set_category_hidden"));
    expect(calls).toContainEqual(["set_category_hidden", { name: "Dining", hidden: true }]);
  });
});

async function vi_wait(f: () => boolean) {
  for (let i = 0; i < 50 && !f(); i++) await new Promise((r) => setTimeout(r, 5));
}
