import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import PlanCheck from "./PlanCheck.svelte";

afterEach(cleanup);

const check = {
  complete: false,
  summary: "Not yet: 2 things to look at. Start with social security, healthcare costs.",
  looksGood: ["Income"],
  gaps: [
    { key: "social_security", title: "Social Security", detail: "No Social Security for you.", page: "Import", weight: "high" },
    { key: "health", title: "Healthcare costs", detail: "Not in the plan.", page: "Retirement", field: "Include healthcare estimates", weight: "normal" },
  ],
};

describe("PlanCheck", () => {
  it("asks only when you press the button, then lists each gap", async () => {
    const invoke = vi.fn(async () => check);
    render(PlanCheck, { invoke });
    expect(invoke).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByText("Is my plan complete?"));
    expect(await screen.findAllByTestId("plan-gap")).toHaveLength(2);
    expect(screen.getByText(/Not yet: 2 things/)).toBeTruthy();
    expect(screen.getByText("matters most")).toBeTruthy();
    expect(screen.getByText("Looks good: Income.")).toBeTruthy();
  });

  it("goes to the page that fixes a gap", async () => {
    const onnavigate = vi.fn();
    render(PlanCheck, { invoke: vi.fn(async () => check), onnavigate });
    await fireEvent.click(screen.getByText("Is my plan complete?"));
    await fireEvent.click(await screen.findByLabelText("Fix Social Security"));
    expect(onnavigate).toHaveBeenCalledWith("Import");
  });

  it("says when the plan is complete", async () => {
    render(PlanCheck, { invoke: vi.fn(async () => ({ complete: true, summary: "Your plan looks complete.", gaps: [], looksGood: [] })) });
    await fireEvent.click(screen.getByText("Is my plan complete?"));
    await waitFor(() => expect(screen.getByText("Your plan looks complete.")).toBeTruthy());
  });
});
