import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import WeeklyRecap from "./WeeklyRecap.svelte";

afterEach(cleanup);

const recap = {
  weekOf: "2026-12-07",
  spentCents: 15_000,
  priorWeekCents: 12_500,
  bills: [{ payee: "STREAMFLIX", cents: 1_500, day: "2026-12-18" }],
  budget: { spentCents: 100_000, budgetCents: 200_000, monthGonePct: 45 },
  moves: [{ kind: "fees", text: "You paid $35 in bank fees in the last 90 days.", yearlyCents: 14_194, page: "Transactions" }],
  seen: false,
};

describe("WeeklyRecap", () => {
  it("shows the week, bills, budget pace and savings found, and closes for the week", async () => {
    const calls: [string, unknown][] = [];
    const onnavigate = vi.fn();
    const invoke = async (c: string, a?: unknown) => (calls.push([c, a]), c === "weekly_recap" ? recap : undefined);
    render(WeeklyRecap, { props: { invoke, onnavigate } });
    const card = await screen.findByTestId("weekly-recap");
    expect(card.textContent).toContain("You spent $150, $25 more than the week before.");
    expect(card.textContent).toContain("used 50% of your budget with 45% of the month gone");
    expect(card.textContent).toContain("STREAMFLIX");
    expect(screen.getByTestId("saving-moves").textContent).toContain("About $142 a year.");
    await fireEvent.click(screen.getByRole("button", { name: "Open Transactions" }));
    expect(onnavigate).toHaveBeenCalledWith("Transactions");
    await fireEvent.click(screen.getByRole("button", { name: "Done for this week" }));
    expect(calls).toContainEqual(["mark_recap_seen", { weekOf: "2026-12-07" }]);
    await vi.waitFor(() => expect(screen.queryByTestId("weekly-recap")).toBeNull());
    await fireEvent.click(screen.getByRole("button", { name: "Show this week's recap" }));
    expect(screen.getByTestId("weekly-recap")).toBeTruthy();
  });
});
