import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import InPlans from "./InPlans.svelte";
import PlanTag from "./PlanTag.svelte";

afterEach(cleanup);

describe("InPlans", () => {
  it("shows which alternates have the item and changes them", async () => {
    let rows = [
      { plan: 1, name: "Stay", included: true, changed: false },
      { plan: 2, name: "Move", included: true, changed: true },
    ];
    const invoke = vi.fn(async (cmd: string, args?: unknown) => {
      if (cmd === "item_plans") return rows;
      if (cmd === "set_item_plans") {
        const inc = (args as { include: number[] }).include;
        rows = rows.map((r) => ({ ...r, included: inc.includes(r.plan) }));
        return rows;
      }
      return null;
    });
    render(InPlans, { invoke, key: "household", list: "events", id: "e1", label: "New roof" });
    const chip = await screen.findByRole("button", { name: "In plans for New roof: All plans" });
    await fireEvent.click(chip);
    expect(screen.getByText(/changed there/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("checkbox", { name: "Stay" }));
    expect(invoke).toHaveBeenCalledWith("set_item_plans", { key: "household", list: "events", id: "e1", include: [2] });
    expect(await screen.findByRole("button", { name: "In plans for New roof: Base + 1 of 2 alternates" })).toBeTruthy();
  });

  it("stays hidden with no alternates or for an unsaved item", async () => {
    const invoke = vi.fn(async () => []);
    render(InPlans, { invoke, key: "household", list: "events", id: "e1" });
    render(InPlans, { invoke, key: "household", list: "events" });
    await Promise.resolve();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("PlanTag", () => {
  it("tags items an alternate changed or has on its own", () => {
    render(PlanTag, { plan: 3, states: { a: "changed", b: "added" }, list: "streams", id: "a", label: "Job" });
    render(PlanTag, { plan: 3, states: { a: "changed", b: "added" }, list: "streams", id: "b", label: "Gig" });
    render(PlanTag, { plan: 3, states: {}, list: "streams", id: "c", label: "Rent" });
    expect(screen.getByText("Changed in this plan")).toBeTruthy();
    expect(screen.getByText("Only in this plan")).toBeTruthy();
    expect(screen.getAllByText(/in this plan/).length).toBe(2);
  });
});
