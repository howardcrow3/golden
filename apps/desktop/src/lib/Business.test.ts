import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Business from "./Business.svelte";
import Settings from "./Settings.svelte";

afterEach(cleanup);

const accounts = [
  { id: 1, name: "Checking", kind: "checking", balanceCents: 0, openingCents: 0, amountsReversed: null, side: "personal" },
  { id: 2, name: "Biz card", kind: "credit", balanceCents: 0, openingCents: 0, amountsReversed: null, side: "business" },
];

function fake(start = false) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  let on = start;
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "business_enabled") return on;
    if (cmd === "set_business_enabled") { on = Boolean(args?.on); return null; }
    if (cmd === "accounts") return accounts;
    return null;
  };
  return { invoke, calls };
}

describe("Business settings", () => {
  it("is off by default and shows no accounts until turned on", async () => {
    const { invoke, calls } = fake();
    render(Business, { invoke });
    const sw = (await screen.findByTestId("business-switch")) as HTMLInputElement;
    expect(sw.checked).toBe(false);
    expect(screen.queryAllByTestId("account-side").length).toBe(0);
    await fireEvent.click(sw);
    expect((await screen.findAllByTestId("account-side")).length).toBe(2);
    expect(calls).toContainEqual(["set_business_enabled", { on: true }]);
  });

  it("shows each account's side and saves a change", async () => {
    const { invoke, calls } = fake(true);
    render(Business, { invoke });
    const pick = (await screen.findByLabelText("Side for Checking")) as HTMLSelectElement;
    expect(pick.value).toBe("personal");
    expect((screen.getByLabelText("Side for Biz card") as HTMLSelectElement).value).toBe("business");
    await fireEvent.change(pick, { target: { value: "business" } });
    expect(calls).toContainEqual(["set_account_side", { accountId: 1, side: "business" }]);
  });

  it("shows an error and leaves the switch as it was", async () => {
    const invoke = async (cmd: string) => {
      if (cmd === "business_enabled") return false;
      throw new Error("Golden is read only until you buy it.");
    };
    render(Business, { invoke });
    const sw = (await screen.findByTestId("business-switch")) as HTMLInputElement;
    await fireEvent.click(sw);
    expect((await screen.findByRole("alert")).textContent).toMatch(/read only/);
    expect(sw.checked).toBe(false);
  });

  it("is a tab in Settings", async () => {
    render(Settings, { onclose: () => {} });
    expect(screen.getByRole("tab", { name: "Business" })).toBeTruthy();
  });
});
