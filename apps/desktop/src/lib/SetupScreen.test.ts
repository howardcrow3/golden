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
  return { stage, stages, later: all.filter((s) => s.status === "later"), payNames: {} };
}

const recurring = [
  { payee: "ACME PAYROLL", cadence: "monthly", typicalCents: 384000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: 4608000 },
  { payee: "NETFLIX.COM", cadence: "monthly", typicalCents: -1549, timesSeen: 6, lastSeen: "2026-11-03", nextExpected: "2026-12-03", yearlyCents: -18588, category: "Subscriptions" },
];
let accounts: { id: number; name: string; kind: string; balanceCents: number }[] = [{ id: 1, name: "Chase checking", kind: "checking", balanceCents: 100000 }];
/** Leave the one-screen-at-a-time walk for the stage's list. */
async function toList() {
  await fireEvent.click(await screen.findByRole("button", { name: /^All of stage/ }));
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
    if (cmd === "hide_onboarding") {
      stage = 4;
      return { ...state(stage, answers), inSidebar: !args!.hidden };
    }
    if (cmd === "skip_onboarding") {
      stage = 4;
      return state(stage, answers);
    }
    if (cmd === "back_onboarding_stage") {
      stage = (args!.stage as number) - 1;
      return state(stage, answers);
    }
    if (cmd === "set_onboarding_pay_name") return { ...state(stage, answers), payNames: { [args!.payee as string]: args!.name as string } };
    if (cmd === "recurring") return recurring;
    if (cmd === "accounts") return accounts;
    if (cmd === "downloads_folder") return "/Users/me/Downloads";
    if (cmd === "watched_folders") return [];
    if (cmd === "cancel_marks") return [];
    if (cmd === "set_cancel_mark") return args!.on ? [args!.payee] : [];
    throw new Error(`not in this test: ${cmd}`);
  });
  return { invoke, calls };
}

describe("Set up Golden", () => {
  it("shows the current stage's sections in the list control with their answers", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    await toList();
    expect(await screen.findByRole("heading", { name: "Stage 1 title" })).toBeTruthy();
    expect(screen.getByRole("list", { name: "Stage 1 sections" })).toBeTruthy();
    expect(screen.getByText(/Found/)).toBeTruthy();
    expect(screen.getAllByText("Not answered")).toHaveLength(2);
    // Stage 2 and 3 sections wait for their stage.
    expect(screen.queryByText("Pay")).toBeNull();
  });
  it("keeps Finish greyed with the reason until every section is answered", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    await toList();
    const finish = (await screen.findByRole("button", { name: "Finish stage 1" })) as HTMLButtonElement;
    expect(finish.disabled).toBe(true);
    expect(finish.title).toContain("Investments and retirement");
    await fireEvent.click(screen.getByRole("button", { name: "I don't have any investments and retirement" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Do loans and mortgage later" }));
    expect(await screen.findByText("I don't have any")).toBeTruthy();
    expect(within(await screen.findByTestId("left-for-later")).getByText("Loans and mortgage")).toBeTruthy();
    expect(((await screen.findByRole("button", { name: "Finish stage 1" })) as HTMLButtonElement).disabled).toBe(false);
  });
  it("lists a stage like the Setup mock: Continue with the next section, and what's been revealed so far", async () => {
    const { invoke } = fakeApp(state(2));
    render(SetupScreen, { invoke });
    await toList();
    expect(await screen.findByRole("heading", { name: "Set up Golden" })).toBeTruthy();
    expect(screen.getByText(/One of three stages done/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /^Continue with / }));
    expect((await screen.findByTestId("setup-step")).dataset.step).toBe("pay");
    await toList();
    await fireEvent.click(screen.getByRole("button", { name: "See your money, all in one place again" }));
    expect((await screen.findByRole("dialog")).dataset.stage).toBe("1");
  });
  it("takes an answer back from Left for later", async () => {
    const { invoke } = fakeApp();
    render(SetupScreen, { invoke });
    await toList();
    await fireEvent.click(await screen.findByRole("button", { name: "Do loans and mortgage later" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Answer Loans and mortgage now" }));
    await vi.waitFor(() => expect(within(screen.getByTestId("left-for-later")).queryByText("Loans and mortgage")).toBeNull());
  });
  it("walks a stage one screen at a time: pay names, then on", async () => {
    const { invoke, calls } = fakeApp(state(2));
    render(SetupScreen, { invoke });
    const step = await screen.findByTestId("setup-step");
    expect(step.dataset.step).toBe("pay");
    expect(screen.getByText("Stage 2 of 3")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Is this your pay?" })).toBeTruthy();
    expect(await within(step).findByText("Acme payroll")).toBeTruthy();
    expect(within(step).queryByText("NETFLIX.COM")).toBeNull();
    const whose = within(step).getByLabelText("Whose pay is ACME PAYROLL");
    await fireEvent.change(whose, { target: { value: "Jordan" } });
    expect(calls).toContain("set_onboarding_pay_name");
    // Pay is the only stage 2 section in this fake, so its button finishes the stage.
    await fireEvent.click(screen.getByRole("button", { name: "Finish stage 2" }));
    expect(calls).toContain("finish_onboarding_stage");
  });
  it("goes back from the first step of a stage to the stage before", async () => {
    const { invoke, calls } = fakeApp(state(2));
    render(SetupScreen, { invoke });
    expect((await screen.findByTestId("setup-step")).dataset.step).toBe("pay");
    await fireEvent.click(screen.getByRole("button", { name: "Back to stage 1" }));
    expect(calls).toContain("back_onboarding_stage");
    await vi.waitFor(() => expect(screen.getByTestId("setup-step").dataset.step).toBe("accounts"));
  });
  it("opens stage 1 as one Add your accounts screen; Continue leaves what's missing for later and finishes", async () => {
    const { invoke, calls } = fakeApp();
    render(SetupScreen, { invoke });
    await toList();
    await fireEvent.click(await screen.findByRole("button", { name: "Add statements: Loans and mortgage" }));
    const step = await screen.findByTestId("setup-step");
    expect(step.dataset.step).toBe("accounts");
    expect(screen.getByRole("heading", { name: "Add your accounts" })).toBeTruthy();
    expect(within(step).getByRole("button", { name: "Connect Chase" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Do it later" })).toBeNull();
    await fireEvent.click(await screen.findByRole("button", { name: "Continue with 1 account" }));
    await vi.waitFor(() => expect(calls).toContain("finish_onboarding_stage"));
    expect(calls.filter((c) => c === "set_onboarding_answer")).toHaveLength(2);
    expect((await screen.findByRole("dialog")).dataset.stage).toBe("1");
  });
  it("greets a first open with the three stages, until Add your accounts", async () => {
    const { invoke } = fakeApp(state(1, { banks: "open" }));
    const s = state(1);
    s.stages[0].sections.forEach((x) => (x.status = "open"));
    const inv = vi.fn(async (cmd: string, args?: Record<string, unknown>) => (cmd === "onboarding" ? s : invoke(cmd, args)));
    render(SetupScreen, { invoke: inv });
    expect(await screen.findByRole("heading", { name: /whole financial picture in three short stages/ })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Add your accounts" }));
    expect(await screen.findByTestId("setup-step")).toBeTruthy();
    expect(localStorage.getItem("golden.setup.welcomed")).toBe("1");
  });
  it("finishes a stage into its reveal, and X goes back to the next stage", async () => {
    const { invoke, calls } = fakeApp(state(1, { investments: "none", loans: "none" }));
    render(SetupScreen, { invoke });
    await toList();
    // Answers start empty in the fake app, so answer the two open sections first.
    await fireEvent.click(await screen.findByRole("button", { name: "I don't have any investments and retirement" }));
    await fireEvent.click(await screen.findByRole("button", { name: "I don't have any loans and mortgage" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Finish stage 1" }));
    expect(calls).toContain("finish_onboarding_stage");
    const dialog = await screen.findByRole("dialog");
    expect(dialog.dataset.stage).toBe("1");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    // The next stage opens on its first step.
    const step = await screen.findByTestId("setup-step");
    expect(step.dataset.step).toBe("pay");
    expect(screen.getByText("Stage 2 of 3")).toBeTruthy();
  });
  it("can skip setup and open everything, and goes to Overview", async () => {
    const { invoke } = fakeApp();
    const onnavigate = vi.fn();
    render(SetupScreen, { invoke, onnavigate });
    await toList();
    await fireEvent.click(await screen.findByRole("button", { name: "Skip setup and open everything" }));
    expect(await screen.findByRole("heading", { name: "Everything in Golden is open" })).toBeTruthy();
    expect(onnavigate).toHaveBeenCalledWith("Overview");
  });
  it("after skipping, Set up Golden lists every stage's sections still to do, not an empty page", async () => {
    const { invoke } = fakeApp(state(4));
    const onnavigate = vi.fn();
    render(SetupScreen, { invoke, onnavigate });
    expect(await screen.findByText("Setup isn't finished")).toBeTruthy();
    for (const n of [1, 2, 3]) expect(screen.getByRole("list", { name: `Stage ${n} sections` })).toBeTruthy();
    // No reveal of an empty net worth when nothing was set up.
    expect(screen.queryByRole("button", { name: "See your net worth again" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Add statements: Loans and mortgage" }));
    expect(onnavigate).toHaveBeenCalled();
  });
  it("I'm done with setup takes it out of the sidebar and goes to Overview", async () => {
    const { invoke, calls } = fakeApp(state(4));
    const onnavigate = vi.fn();
    render(SetupScreen, { invoke, onnavigate });
    await fireEvent.click(await screen.findByRole("button", { name: "I'm done with setup" }));
    await vi.waitFor(() => expect(onnavigate).toHaveBeenCalledWith("Overview"));
    expect(calls).toContain("hide_onboarding");
  });
});
