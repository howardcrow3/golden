import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import SetupScreen from "./SetupScreen.svelte";
import type { Onboarding, OnboardingSection } from "./api";

afterEach(cleanup);
beforeEach(() => localStorage.clear());

const sec = (key: string, stage: number, title: string, status: OnboardingSection["status"], page = "Documents"): OnboardingSection => ({
  key, stage, title, detail: `${title} detail`, status, found: status === "found", page, action: "Add statements",
});
function state(stage: number, answers: Record<string, OnboardingSection["status"]> = {}): Onboarding {
  const all = [
    sec("banks", 1, "Bank accounts and cards", "found"),
    sec("investments", 1, "Investments and retirement", "open"),
    sec("loans", 1, "Loans and mortgage", "open"),
    sec("pay", 2, "Pay", "found", "Recurring"),
    sec("household", 3, "Who is in your household", "open", "Settings > Family"),
  ].map((s) => ({ ...s, status: answers[s.key] ?? s.status }));
  const stages = [1, 2, 3].map((n) => {
    const sections = all.filter((s) => s.stage === n);
    const open = sections.filter((s) => s.status === "open");
    return { n, title: `Stage ${n} title`, blurb: "", sections, canFinish: open.length === 0, whyNot: open.length ? `Answer ${open.map((s) => s.title).join(", ")} first.` : null };
  });
  return { stage, stages, later: all.filter((s) => s.status === "later") };
}

/** A fake app: keeps answers and the stage like fin-app does, and counts calls. */
function fakeApp(start = state(1)) {
  let stage = start.stage;
  const answers: Record<string, OnboardingSection["status"]> = {};
  const calls: string[] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push(cmd);
    if (cmd === "onboarding") return state(stage, answers);
    if (cmd === "set_onboarding_answer") {
      if (args!.answer) answers[args!.key as string] = args!.answer as OnboardingSection["status"];
      else delete answers[args!.key as string];
      return state(stage, answers);
    }
    if (cmd === "finish_onboarding_stage") {
      stage = (args!.stage as number) + 1;
      return state(stage, answers);
    }
    if (cmd === "skip_onboarding") {
      stage = 4;
      return state(stage, answers);
    }
    throw new Error(`not in this test: ${cmd}`);
  });
  return { invoke, calls };
}

describe("Set up Golden", () => {
  it("shows the current stage's sections in the list control with their answers", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    expect(await screen.findByRole("heading", { name: "Stage 1 title" })).toBeTruthy();
    expect(screen.getByRole("grid", { name: "Stage 1 sections" })).toBeTruthy();
    expect(screen.getByText(/Found/)).toBeTruthy();
    expect(screen.getAllByText("Not answered")).toHaveLength(2);
    // Stage 2 and 3 sections wait for their stage.
    expect(screen.queryByText("Pay")).toBeNull();
  });
  it("keeps Finish greyed with the reason until every section is answered", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    const finish = (await screen.findByRole("button", { name: "Finish stage 1" })) as HTMLButtonElement;
    expect(finish.disabled).toBe(true);
    expect(finish.title).toContain("Investments and retirement");
    await fireEvent.click(screen.getByRole("button", { name: "I don't have any investments and retirement" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Do loans and mortgage later" }));
    expect(await screen.findByText("I don't have any")).toBeTruthy();
    expect(within(await screen.findByTestId("left-for-later")).getByText("Loans and mortgage")).toBeTruthy();
    expect(((await screen.findByRole("button", { name: "Finish stage 1" })) as HTMLButtonElement).disabled).toBe(false);
  });
  it("takes an answer back from Left for later", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Do loans and mortgage later" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Answer Loans and mortgage now" }));
    await vi.waitFor(() => expect(screen.queryByTestId("left-for-later")).toBeNull());
  });
  it("opens the screen that does a section", async () => {
    const { invoke } = fakeApp();
    const onnavigate = vi.fn();
    render(SetupScreen, { invoke, onnavigate });
    await fireEvent.click(await screen.findByRole("button", { name: "Add statements: Investments and retirement" }));
    expect(onnavigate).toHaveBeenCalledWith("Documents");
  });
  it("finishes a stage into its reveal, and X goes back to the next stage", async () => {
    const { invoke, calls } = fakeApp(state(1, { investments: "none", loans: "none" }));
    render(SetupScreen, { invoke });
    // Answers start empty in the fake app, so answer the two open sections first.
    await fireEvent.click(await screen.findByRole("button", { name: "I don't have any investments and retirement" }));
    await fireEvent.click(await screen.findByRole("button", { name: "I don't have any loans and mortgage" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Finish stage 1" }));
    expect(calls).toContain("finish_onboarding_stage");
    const dialog = await screen.findByRole("dialog");
    expect(dialog.dataset.stage).toBe("1");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(await screen.findByRole("heading", { name: "Stage 2 title" })).toBeTruthy();
  });
  it("can skip setup and open everything", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Skip setup and open everything" }));
    expect(await screen.findByRole("heading", { name: "Everything in Golden is open" })).toBeTruthy();
  });
});
