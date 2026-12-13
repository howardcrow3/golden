import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import RecentlyDeleted from "./RecentlyDeleted.svelte";

afterEach(cleanup);

describe("RecentlyDeleted", () => {
  it("lists deleted lines and restores one", async () => {
    let trash = [{ id: 7, deletedAt: "2026-12-14", day: "2026-12-01", payee: "Corner Cafe", cents: -4000, account: "Checking" }];
    const calls: [string, unknown][] = [];
    let changed = 0;
    const invoke = async (c: string, a?: unknown) => {
      calls.push([c, a]);
      if (c === "recently_deleted") return trash;
      if (c === "restore_transaction") trash = [];
    };
    render(RecentlyDeleted, { props: { invoke, onchange: () => changed++ } });
    expect(await screen.findByText("Corner Cafe")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Restore Corner Cafe on 2026-12-01" }));
    expect(calls).toContainEqual(["restore_transaction", { id: 7 }]);
    expect(await screen.findByText("Nothing deleted in the last 30 days.")).toBeTruthy();
    expect(changed).toBe(1);
  });
});
