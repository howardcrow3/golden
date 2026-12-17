import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Rules from "./Rules.svelte";

afterEach(cleanup);

const saved = {
  id: 1,
  name: "",
  enabled: true,
  when: { merchant: { how: "contains", text: "costco" }, minCents: 20000 },
  then: { category: "Household", addTags: ["bulk"] },
  summary: 'When merchant contains "costco", amount at least $200.00: file under Household, tag bulk',
};

function fake(over: Record<string, (a?: unknown) => unknown> = {}) {
  return vi.fn(async (c: string, a?: unknown) => {
    if (over[c]) return over[c](a);
    if (c === "smart_rules") return [saved];
    if (c === "accounts") return [{ id: 1, name: "Checking" }, { id: 2, name: "Card" }];
    if (c === "owner_choices") return [];
    if (c === "preview_smart_rule") return { summary: "When …", matched: 3, wouldChange: 2, closed: 1, lines: [{ id: 9, day: "2026-10-05", payee: "COSTCO WHSE", amountCents: -32000, account: "Checking", changes: ["Category: Groceries → Household"] }] };
    if (c === "save_smart_rule") return { ...(a as { rule: object }).rule, id: 2, summary: "s" };
    if (c === "apply_smart_rule") return 2;
    return undefined;
  });
}

describe("Rules", () => {
  it("lists saved rules with their summary", async () => {
    render(Rules, { invoke: fake() });
    const row = await screen.findByTestId("rule-row");
    expect(row.textContent).toContain("file under Household");
  });

  it("builds a rule from the form, previews it, then saves and applies it", async () => {
    const invoke = fake();
    const onchange = vi.fn();
    render(Rules, { invoke, onchange });
    await fireEvent.click(await screen.findByText("New rule"));
    await fireEvent.input(screen.getByLabelText("Merchant text"), { target: { value: " Costco " } });
    await fireEvent.change(screen.getByLabelText("Money in or out"), { target: { value: "out" } });
    await fireEvent.input(screen.getByLabelText("Smallest amount"), { target: { value: "$200" } });
    await fireEvent.change(screen.getByLabelText("Account"), { target: { value: "2" } });
    await fireEvent.input(screen.getByLabelText("Rename merchant to"), { target: { value: "Costco" } });
    await fireEvent.input(screen.getByLabelText("File under category"), { target: { value: "Household" } });
    await fireEvent.input(screen.getByLabelText("Add tags"), { target: { value: "bulk, big" } });
    await fireEvent.click(screen.getByLabelText(/Hide from spending/));
    await fireEvent.click(screen.getByText("Check what it changes"));
    const rule = {
      id: 0,
      name: "",
      enabled: true,
      when: { merchant: { how: "contains", text: "Costco" }, direction: "out", minCents: 20000, accounts: [2] },
      then: { category: "Household", rename: "Costco", addTags: ["bulk", "big"], hide: true },
    };
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("preview_smart_rule", { rule }));
    const p = await screen.findByTestId("rule-preview");
    expect(p.textContent).toContain("Matches 3 lines; 2 would change.");
    expect(p.textContent).toContain("1 in closed months");
    expect(p.textContent).toContain("Groceries → Household");
    await fireEvent.click(screen.getByText("Use it and change these 2"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("save_smart_rule", { rule }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("apply_smart_rule", { id: 2 }));
    expect((await screen.findByRole("status")).textContent).toContain("2 existing lines changed");
    await waitFor(() => expect(onchange).toHaveBeenCalled());
  });

  it("makes a two-way split that adds up to 100%", async () => {
    const invoke = fake();
    render(Rules, { invoke, business: true });
    await fireEvent.click(await screen.findByText("New rule"));
    await fireEvent.input(screen.getByLabelText("Merchant text"), { target: { value: "verizon" } });
    await fireEvent.click(screen.getByLabelText("Split it"));
    await fireEvent.input(screen.getByLabelText("Split share percent"), { target: { value: "40" } });
    await fireEvent.input(screen.getByLabelText("Split first category"), { target: { value: "Phone" } });
    await fireEvent.input(screen.getByLabelText("Split second category"), { target: { value: "Phone" } });
    await fireEvent.click(screen.getByText("Check what it changes"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("preview_smart_rule", {
        rule: expect.objectContaining({ then: { split: [{ category: "Phone", basisPoints: 4000 }, { category: "Phone", basisPoints: 6000, side: "business" }] } }),
      }),
    );
  });

  it("shows why a rule is refused", async () => {
    const invoke = fake({ preview_smart_rule: () => { throw new Error("Add at least one condition."); } });
    render(Rules, { invoke });
    await fireEvent.click(await screen.findByText("New rule"));
    await fireEvent.click(screen.getByText("Check what it changes"));
    expect((await screen.findByRole("alert")).textContent).toContain("Add at least one condition.");
  });

  it("refuses an amount that isn't a number before asking", async () => {
    const invoke = fake();
    render(Rules, { invoke });
    await fireEvent.click(await screen.findByText("New rule"));
    await fireEvent.input(screen.getByLabelText("Smallest amount"), { target: { value: "lots" } });
    await fireEvent.click(screen.getByText("Check what it changes"));
    expect((await screen.findByRole("alert")).textContent).toContain("isn't a number");
    expect(invoke).not.toHaveBeenCalledWith("preview_smart_rule", expect.anything());
  });

  it("moves, applies and removes saved rules", async () => {
    const invoke = fake();
    render(Rules, { invoke });
    await fireEvent.click(await screen.findByLabelText("Apply rule 1 to existing lines"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("apply_smart_rule", { id: 1 }));
    await fireEvent.click(screen.getByLabelText("Remove rule 1"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("delete_smart_rule", { id: 1 }));
  });

  it("loads a saved rule into the form to edit", async () => {
    const invoke = fake();
    render(Rules, { invoke });
    await fireEvent.click(await screen.findByLabelText("Edit rule 1"));
    expect((screen.getByLabelText("Merchant text") as HTMLInputElement).value).toBe("costco");
    expect((screen.getByLabelText("Smallest amount") as HTMLInputElement).value).toBe("200.00");
    expect((screen.getByLabelText("File under category") as HTMLInputElement).value).toBe("Household");
  });
});

describe("Rules and goals", () => {
  it("can count matching lines toward a save-up goal", async () => {
    const invoke = fake({
      goals: () => [
        { id: "aaaaaaaaaaaa", name: "Trip", kind: "save" },
        { id: "bbbbbbbbbbbb", name: "Visa", kind: "pay_down" },
      ],
    });
    render(Rules, { invoke });
    await fireEvent.click(await screen.findByText("New rule"));
    await fireEvent.input(screen.getByLabelText("Merchant text"), { target: { value: "ally" } });
    const pick = (await screen.findByLabelText("Count toward goal")) as HTMLSelectElement;
    expect([...pick.options].map((o) => o.textContent)).toEqual(["no goal", "Trip"]);
    await fireEvent.change(pick, { target: { value: "aaaaaaaaaaaa" } });
    await fireEvent.click(screen.getByText("Check what it changes"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("preview_smart_rule", {
        rule: { id: 0, name: "", enabled: true, when: { merchant: { how: "contains", text: "ally" } }, then: { goal: "aaaaaaaaaaaa" } },
      }),
    );
  });
});
