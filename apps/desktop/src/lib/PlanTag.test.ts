import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import PlanTag from "./PlanTag.svelte";

describe("PlanTag", () => {
  afterEach(cleanup);

  it("tags an item changed in an alternate and can put it in the Base plan", async () => {
    const calls: [string, unknown][] = [];
    let done = 0;
    const invoke = async (c: string, a?: unknown) => {
      calls.push([c, a]);
      return null;
    };
    render(PlanTag, { invoke, plan: 4, states: { abc: "changed" }, key: "goals", list: "", id: "abc", label: "Car", onbase: () => (done += 1) });
    expect(screen.getByText("Changed in this plan")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Use this version of Car in the Base plan" }));
    await waitFor(() => expect(done).toBe(1));
    expect(calls).toContainEqual(["use_in_base", { plan: 4, key: "goals", list: "", id: "abc" }]);
  });

  it("shows nothing extra for an item the alternate didn't change", () => {
    render(PlanTag, { plan: 4, states: {}, list: "events", id: "abc", label: "Roof" });
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("shows the error when the Base plan can't take it", async () => {
    const invoke = async () => {
      throw new Error("That item isn't in this plan.");
    };
    render(PlanTag, { invoke, plan: 4, states: { abc: "added" }, list: "events", id: "abc", label: "Boat" });
    expect(screen.getByText("Only in this plan")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("isn't in this plan"));
  });
});
