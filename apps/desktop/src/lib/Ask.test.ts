import { afterEach, describe, expect, it, vi } from "vitest";
import { TOUR } from "./tour";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Ask from "./Ask.svelte";

afterEach(cleanup);

const answer = {
  understood: true,
  text: "Last month you spent $1,531.00.",
  facts: [{ label: "Spent", cents: 153100 }],
  behind: [{ id: 1, day: "2026-10-12", payee: "LANDLORD RENT", memo: "", amountCents: -150000, category: "Rent", account: "Checking" }],
};

describe("Ask", () => {
  it("is disabled until there is a question", () => {
    render(Ask, { invoke: async () => answer });
    expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(true);
  });
  it("sends the question and shows the answer with the lines behind it", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    render(Ask, { invoke: async (c: string, a?: Record<string, unknown>) => (c.startsWith("ai_") || calls.push([c, a]), answer) });
    await fireEvent.input(screen.getByLabelText("Question"), { target: { value: "How much did I spend last month?" } });
    await fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    const card = await screen.findByTestId("answer");
    expect(card.textContent).toMatch(/Last month you spent \$1,531\.00/);
    expect(screen.getByTestId("behind").textContent).toMatch(/LANDLORD RENT.*-\$1,500\.00.*Rent/);
    expect(calls[0]).toEqual(["ask", { question: "How much did I spend last month?" }]);
  });
  it("asks a question handed over by the command palette straight away", async () => {
    const calls: string[] = [];
    render(Ask, { invoke: async (c: string, a?: Record<string, unknown>) => (c === "ask" && calls.push(String(a?.question)), answer), start: "What did I spend?" });
    await screen.findByTestId("answer");
    expect(calls).toEqual(["What did I spend?"]);
  });
  it("example questions run straight away", async () => {
    const calls: string[] = [];
    render(Ask, { invoke: async (c: string, a?: Record<string, unknown>) => (c.startsWith("ai_") || calls.push(String(a?.question)), answer) });
    await fireEvent.click(screen.getByRole("button", { name: "What is my net worth?" }));
    await screen.findByTestId("answer");
    expect(calls).toEqual(["What is my net worth?"]);
  });
  it("shows an error", async () => {
    render(Ask, { invoke: async () => { throw new Error("locked"); } });
    await fireEvent.click(screen.getByRole("button", { name: "What is my net worth?" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/locked/);
  });
  it("runs a tour against the user's own numbers, stop by stop", async () => {
    const calls: string[] = [];
    const onnavigate = vi.fn();
    render(Ask, { props: { invoke: async (c: string, a?: Record<string, unknown>) => (c.startsWith("ai_") || calls.push(String(a?.question)), answer), onnavigate } });
    await fireEvent.click(screen.getByRole("button", { name: "Show me around with my own numbers" }));
    expect((await screen.findByTestId("tour")).textContent).toContain(`Tour 1 of ${TOUR.length}: Where your money goes`);
    await screen.findByTestId("answer");
    expect(calls).toEqual([TOUR[0].question]);
    await fireEvent.click(screen.getByRole("button", { name: "Open Transactions" }));
    expect(onnavigate).toHaveBeenCalledWith("Transactions");
    for (let i = 1; i < TOUR.length; i++) {
      await fireEvent.click(screen.getByRole("button", { name: "Next" }));
      await vi.waitFor(() => expect(calls.length).toBe(i + 1));
    }
    expect(calls).toEqual(TOUR.map((t) => t.question));
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.queryByTestId("tour")).toBeNull();
  });
});

describe("Ask proposes changes", () => {
  afterEach(cleanup);
  const batch = {
    id: "ask-1",
    intro: "I found 2 changes you might want. Nothing changes until you approve.",
    proposals: [
      { id: "p1", at: 1, change: { kind: "rule" }, summary: "Remember: file TACO PLACE under Dining from now on", reason: "Suggested by Ask", status: "pending", result: null },
      { id: "p2", at: 2, change: { kind: "budget" }, summary: "Monthly budget of $304.00 for Groceries", reason: "Suggested by Ask", status: "pending", result: null },
    ],
  };
  it("shows a batch and approves only what stays ticked", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (c: string, a?: Record<string, unknown>) => {
      calls.push([c, a]);
      if (c === "ask_changes") return batch;
      if (c === "decide_ask_batch") return { approved: 1, declined: 1, failed: [] };
      return null;
    };
    render(Ask, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Tidy up my categories and budgets" }));
    const card = await screen.findByTestId("change-batch");
    expect(card.textContent).toContain("TACO PLACE under Dining");
    expect(calls.some(([c]) => c === "ask")).toBe(false);
    await fireEvent.click(screen.getByLabelText(/Monthly budget/));
    await fireEvent.click(screen.getByRole("button", { name: "Approve 1 selected" }));
    expect((await screen.findByRole("status")).textContent).toContain("Approved 1, skipped 1.");
    expect(calls).toContainEqual(["decide_ask_batch", { batch: "ask-1", approve: ["p1"] }]);
  });
  it("falls back to a plain answer when there is nothing to change", async () => {
    const invoke = async (c: string) => (c === "ask_changes" ? null : answer);
    render(Ask, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "What is my net worth?" }));
    expect(await screen.findByTestId("answer")).toBeTruthy();
  });
});
