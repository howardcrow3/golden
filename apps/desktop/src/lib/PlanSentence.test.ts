import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import PlanSentence from "./PlanSentence.svelte";

afterEach(cleanup);

const summary = { sentence: "You can retire at 63 and spend $6,200 a month (in today's dollars) with a 85% chance the money lasts to 95.", tone: "good", successRate: 0.85, horizonAge: 95, monthlySpendingCents: 620000, retireAge: 63, example: false };

describe("PlanSentence", () => {
  it("shows the plan in one sentence and links to it", async () => {
    const onnavigate = vi.fn();
    render(PlanSentence, { invoke: vi.fn(async () => summary), onnavigate });
    const el = await screen.findByTestId("plan-sentence");
    expect(el.textContent).toContain("retire at 63");
    expect(el.className).toContain("good");
    await fireEvent.click(screen.getByText("See the plan"));
    expect(onnavigate).toHaveBeenCalledWith("Retirement");
  });

  it("invites you to make an example plan your own", async () => {
    render(PlanSentence, { invoke: vi.fn(async () => ({ ...summary, example: true })), onnavigate: vi.fn() });
    expect(await screen.findByText("Make it yours")).toBeTruthy();
  });

  it("shows nothing when the plan can't run", async () => {
    const invoke = vi.fn(async () => {
      throw new Error("Add a birth date.");
    });
    render(PlanSentence, { invoke });
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByTestId("plan-sentence")).toBeNull();
  });
});
