import { describe, expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/svelte";
import StatTiles from "./StatTiles.svelte";
import GoalsWidget from "./GoalsWidget.svelte";
import { resolveInvoke, type Invoke } from "./api";
import { changed } from "./dataChanges.svelte";

/** A backend whose saved retirement age changes when the household is saved. */
function backend() {
  let retireAge = 62;
  const calls: string[] = [];
  const invoke: Invoke = async (cmd, args) => {
    calls.push(cmd);
    if (cmd === "save_household") retireAge = (args as { retireAge: number }).retireAge;
    if (cmd === "plan_summary")
      return { sentence: "", tone: "good", successRate: 0.9, horizonAge: 95, monthlySpendingCents: 0, retireAge, example: false };
    if (cmd === "goals") return calls.filter((c) => c === "set_goal").length ? [{ id: 1, name: "Boat", kind: "save", targetCents: 100, savedCents: 0 }] : [];
    return null;
  };
  return { invoke, calls };
}

describe("screens refresh when data changes anywhere", () => {
  it("Overview's Retire at tile follows a household saved on another screen", async () => {
    const { invoke, calls } = backend();
    render(StatTiles, { invoke });
    expect(await screen.findByText("Retire at 62")).toBeTruthy();
    // Settings > Family saves through the same invoke wrapper every screen uses.
    await (await resolveInvoke(invoke))("save_household", { retireAge: 60 });
    expect(await screen.findByText("Retire at 60")).toBeTruthy();
    expect(calls.filter((c) => c === "plan_summary")).toHaveLength(2);
  });

  it("refreshes for changes the shell announces (partner sync, Inbox imports)", async () => {
    const { invoke, calls } = backend();
    render(StatTiles, { invoke });
    await screen.findByText("Retire at 62");
    changed(["accounts"]);
    await waitFor(() => expect(calls.filter((c) => c === "plan_summary")).toHaveLength(2));
  });

  it("ignores changes to data a widget doesn't show", async () => {
    const { invoke, calls } = backend();
    render(GoalsWidget, { invoke });
    await waitFor(() => expect(calls).toContain("goals"));
    changed(["settings"]);
    await new Promise((r) => setTimeout(r, 20));
    expect(calls.filter((c) => c === "goals")).toHaveLength(1);
    changed(["goals"]);
    await waitFor(() => expect(calls.filter((c) => c === "goals")).toHaveLength(2));
  });
});
