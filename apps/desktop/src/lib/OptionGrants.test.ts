import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import OptionGrants from "./OptionGrants.svelte";

afterEach(cleanup);

const summary = {
  grants: [
    { index: 0, name: "Acme", kind: "iso", vested: 1400, unvested: 3400, exercisable: 1400, exercisableSpreadCents: 1_400_000, nextVest: "2026-06-15", nextVestShares: 100, years: [{ year: 2026, shares: 700, spreadCents: 700_000 }] },
  ],
  amt: { wagesCents: 15_000_000, filing: "single", freeSpreadCents: 3_500_000, isoSpreadCents: 1_400_000, amtIfAllCents: 0 },
};
const stored = [{ name: "Acme", kind: "iso", shares: 4800, strikeCents: 200, grantDate: "2025-03-15", cliffMonths: 12, vestMonths: 48, exercised: 0, priceCents: 1200 }];

describe("OptionGrants", () => {
  it("shows a grant's vesting and the AMT room", async () => {
    render(OptionGrants, { invoke: async (cmd: string) => (cmd === "options_summary" ? summary : stored) });
    const row = await screen.findByTestId("grant-row");
    expect(row.textContent).toMatch(/1,400 vested/);
    expect(row.textContent).toMatch(/Next: 100 on 2026-06-15/);
    expect(screen.getByTestId("amt-hint").textContent).toMatch(/about \$35,000 of ISO spread.*fit inside that/);
  });

  it("adds a grant and puts vests in the plan", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "options_summary") return { grants: [], amt: null };
      if (cmd === "option_grants") return [];
      if (cmd === "save_option_grant") return summary;
      if (cmd === "add_options_to_plan") return 4;
    });
    render(OptionGrants, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Add an option grant" }));
    await fireEvent.input(screen.getByLabelText("Grant name"), { target: { value: "Acme" } });
    await fireEvent.change(screen.getByLabelText("Option type"), { target: { value: "nso" } });
    await fireEvent.input(screen.getByLabelText("Grant shares"), { target: { value: "4800" } });
    await fireEvent.input(screen.getByLabelText("Strike price"), { target: { value: "2" } });
    await fireEvent.input(screen.getByLabelText("Share price now"), { target: { value: "12" } });
    await fireEvent.input(screen.getByLabelText("Grant date"), { target: { value: "2025-03-15" } });
    expect(screen.queryByRole("button", { name: /save/i })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(invoke).toHaveBeenCalledWith("save_option_grant", {
      index: null,
      grant: { name: "Acme", kind: "nso", shares: 4800, strikeCents: 200, grantDate: "2025-03-15", cliffMonths: 12, vestMonths: 48, exercised: 0, priceCents: 1200 },
    });
    await waitFor(() => expect(screen.queryByTestId("grant-form")).toBeNull());
  });

  it("explains missing numbers before saving", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "options_summary" ? { grants: [], amt: null } : []));
    render(OptionGrants, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Add an option grant" }));
    expect(screen.getByTestId("grant-save-state").textContent).toContain("Draft");
    await fireEvent.input(screen.getByLabelText("Grant shares"), { target: { value: "100" } });
    await fireEvent.input(screen.getByLabelText("Strike price"), { target: { value: "two" } });
    await fireEvent.input(screen.getByLabelText("Share price now"), { target: { value: "12" } });
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("strike price"), { timeout: 2000 });
    expect(invoke).not.toHaveBeenCalledWith("save_option_grant", expect.anything());
  });

  it("adds vests to the plan from the list", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "options_summary" ? summary : cmd === "add_options_to_plan" ? 4 : stored));
    render(OptionGrants, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Add vests to my plan" }));
    expect((await screen.findByRole("status")).textContent).toContain("Added 4 years of option income");
  });
});
