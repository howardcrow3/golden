import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import AddPicker from "./AddPicker.svelte";

type Call = { c: string; a: Record<string, unknown> };

function setup(kind: "asset" | "debt", answers: Record<string, unknown> = {}) {
  const calls: Call[] = [];
  const invoke = async (c: string, a?: unknown) => {
    calls.push({ c, a: (a ?? {}) as Record<string, unknown> });
    if (c in answers) {
      const v = answers[c];
      if (v instanceof Error) throw v;
      return v;
    }
    return null;
  };
  const onclose = vi.fn();
  const onnavigate = vi.fn();
  const onadded = vi.fn();
  render(AddPicker, { kind, invoke, onclose, onnavigate, onadded });
  return { calls, onclose, onnavigate, onadded };
}

const type = (id: string, v: string) => fireEvent.input(screen.getByTestId(id), { target: { value: v } });

describe("AddPicker", () => {
  afterEach(cleanup);

  it("shows the asset tiles with drawings", () => {
    setup("asset");
    expect(screen.getByText("Add an account or asset")).toBeTruthy();
    for (const id of ["bank", "statements", "ticker", "balance", "home", "vehicle", "valuables", "estimate", "other"]) {
      expect(screen.getByTestId(`tile-${id}`).querySelector("svg")).toBeTruthy();
    }
  });

  it("opens straight on one tile's form when asked, such as a second home from setup", () => {
    render(AddPicker, { kind: "asset", start: "home", invoke: async () => null, onclose: vi.fn() });
    expect(screen.getByRole("heading", { name: "Real estate" })).toBeTruthy();
    expect(screen.queryByTestId("tile-bank")).toBeNull();
  });

  it("sends the bank tile to Banks and closes", async () => {
    const { onnavigate, onclose } = setup("asset");
    await fireEvent.click(screen.getByTestId("tile-bank"));
    expect(onnavigate).toHaveBeenCalledWith("Banks");
    expect(onclose).toHaveBeenCalled();
  });

  it("adds an account at its balance", async () => {
    const { calls, onadded } = setup("asset", { add_manual_account: 7 });
    await fireEvent.click(screen.getByTestId("tile-balance"));
    await type("f-name", "Credit union savings");
    await fireEvent.change(screen.getByTestId("f-account-kind"), { target: { value: "Savings" } });
    await type("f-amount", "12,500");
    await fireEvent.click(screen.getByTestId("f-save"));
    await waitFor(() => expect(screen.getByTestId("add-done").textContent).toContain("$12,500"));
    expect(calls.find((x) => x.c === "add_manual_account")!.a).toEqual({ name: "Credit union savings", kind: "Savings", balanceCents: 1250000 });
    expect(onadded).toHaveBeenCalled();
  });

  it("adds a vehicle with its value", async () => {
    const { calls } = setup("asset");
    await fireEvent.click(screen.getByTestId("tile-vehicle"));
    await type("f-name", "2019 Honda Civic");
    await type("f-amount", "17000");
    await fireEvent.click(screen.getByTestId("f-save"));
    await waitFor(() => expect(calls.some((x) => x.c === "add_holding")).toBe(true));
    expect(calls.find((x) => x.c === "add_holding")!.a).toEqual({ name: "2019 Honda Civic", kind: "Vehicle", valueCents: 1700000 });
  });

  it("adds a holding by ticker, keeping shares and price", async () => {
    const existing = [{ name: "Bond fund", valueCents: 100000, class: "bond", expenseBp: 5, singleStock: false }];
    const { calls } = setup("asset", { holdings: existing });
    await fireEvent.click(screen.getByTestId("tile-ticker"));
    await type("f-ticker", "vti");
    await type("f-shares", "10");
    await type("f-price", "245.10");
    expect(screen.getByTestId("ticker-total").textContent).toContain("$2,451");
    await fireEvent.click(screen.getByTestId("f-save"));
    await waitFor(() => expect(calls.some((x) => x.c === "save_holdings")).toBe(true));
    const saved = calls.find((x) => x.c === "save_holdings")!.a.holdings as Record<string, unknown>[];
    expect(saved).toHaveLength(2);
    expect(saved[1]).toMatchObject({ name: "VTI", ticker: "VTI", shares: 10, priceCents: 24510, valueCents: 245100, class: "stock" });
  });

  it("labels an AI estimate and fills the value only when picked", async () => {
    const { calls } = setup("asset", { estimate_value: { lowCents: 1500000, likelyCents: 1750000, highCents: 2000000, basis: "Typical used prices." } });
    await fireEvent.click(screen.getByTestId("tile-estimate"));
    await fireEvent.change(screen.getByTestId("f-value-kind"), { target: { value: "Vehicle" } });
    await type("f-describe", "2019 Honda Civic EX, 60,000 miles");
    await fireEvent.click(screen.getByTestId("f-estimate"));
    await waitFor(() => expect(screen.getByTestId("estimate-range").textContent).toContain("AI estimate"));
    expect(calls.find((x) => x.c === "estimate_value")!.a).toEqual({ kind: "Vehicle", description: "2019 Honda Civic EX, 60,000 miles" });
    expect((screen.getByTestId("f-amount") as HTMLInputElement).value).toBe("");
    await fireEvent.click(screen.getByTestId("use-likely"));
    expect((screen.getByTestId("f-amount") as HTMLInputElement).value).toBe("17500");
    await fireEvent.click(screen.getByTestId("f-save"));
    await waitFor(() => expect(calls.some((x) => x.c === "add_holding")).toBe(true));
    expect(calls.find((x) => x.c === "add_holding")!.a).toMatchObject({ kind: "Vehicle", valueCents: 1750000 });
  });

  it("shows an estimate error readably", async () => {
    setup("asset", { estimate_value: new Error("No model is set up yet.") });
    await fireEvent.click(screen.getByTestId("tile-estimate"));
    await type("f-describe", "Old guitar");
    await fireEvent.click(screen.getByTestId("f-estimate"));
    await waitFor(() => expect(screen.getByTestId("add-error").textContent).toContain("No model"));
  });

  it("adds a loan with rate, payment worked out from months left", async () => {
    const { calls } = setup("debt", { add_debt: 3 });
    expect(screen.getByText("Add a debt")).toBeTruthy();
    await fireEvent.click(screen.getByTestId("tile-personal"));
    await type("f-name", "Credit union loan");
    await type("f-amount", "200000");
    await type("f-rate", "6");
    await type("f-months", "360");
    expect(screen.getByTestId("debt-preview").textContent).toContain("$1,199.11");
    await fireEvent.click(screen.getByTestId("f-save"));
    await waitFor(() => expect(screen.getByTestId("add-done").textContent).toContain("Loans"));
    expect(calls.find((x) => x.c === "add_debt")!.a.debt).toEqual({ name: "Credit union loan", kind: "Personal loan", owedCents: 20000000, aprBp: 600, paymentCents: 0, termMonths: 360 });
  });

  it("opens the full mortgage form from the mortgage tile", async () => {
    setup("debt", { mortgage_homes: [], preview_mortgage: { complete: false, notes: [], workedOut: [] } });
    await fireEvent.click(screen.getByTestId("tile-mortgage"));
    expect(screen.getByTestId("mortgage-form")).toBeTruthy();
  });

  it("uses placeholders that can't be mistaken for amounts", async () => {
    setup("debt");
    await fireEvent.click(screen.getByTestId("tile-card"));
    for (const id of ["f-amount", "f-rate", "f-payment", "f-months"]) {
      expect((screen.getByTestId(id) as HTMLInputElement).placeholder).not.toMatch(/\d/);
    }
  });

  it("warns when a payment doesn't cover the interest", async () => {
    setup("debt");
    await fireEvent.click(screen.getByTestId("tile-card"));
    await type("f-amount", "10000");
    await type("f-rate", "24");
    await type("f-payment", "100");
    expect(screen.getByTestId("debt-preview").textContent).toContain("doesn't cover the interest");
  });

  it("switches between assets and debts, and Escape steps back then closes", async () => {
    const { onclose } = setup("asset");
    await fireEvent.click(screen.getByTestId("switch-debt"));
    expect(screen.getByTestId("add-picker-debt")).toBeTruthy();
    await fireEvent.click(screen.getByTestId("tile-family"));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByTestId("tile-family")).toBeTruthy();
    expect(onclose).not.toHaveBeenCalled();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).toHaveBeenCalled();
  });
});
