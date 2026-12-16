import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import ChangeOverTime from "./ChangeOverTime.svelte";

afterEach(cleanup);

describe("ChangeOverTime", () => {
  it("shows the default and adds a raise with a new rate after it", async () => {
    const onchange = vi.fn();
    render(ChangeOverTime, { what: "Salary", baseCents: 10_000_000, firstYear: 2027, lastYear: 2040, schedule: {}, onchange });
    expect(screen.getByLabelText("Change over time for Salary").textContent).toMatch(/Keeps pace with inflation\s*\(default\)/);
    await fireEvent.input(screen.getByLabelText("Change year for Salary"), { target: { value: "2030" } });
    await fireEvent.input(screen.getByLabelText("Change amount for Salary"), { target: { value: "10" } });
    await fireEvent.input(screen.getByLabelText("Rate after the change for Salary"), { target: { value: "1" } });
    await fireEvent.input(screen.getByLabelText("Change note for Salary"), { target: { value: "Promotion" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add change" }));
    expect(onchange).toHaveBeenLastCalledWith({ changes: [{ year: 2030, stepBp: 1000, growthBp: 100, note: "Promotion" }] });
  });

  it("explains a bad entry instead of saving it", async () => {
    const onchange = vi.fn();
    render(ChangeOverTime, { what: "spending", income: false, baseCents: 9_000_000, firstYear: 2027, lastYear: 2060, schedule: {}, onchange });
    await fireEvent.click(screen.getByRole("button", { name: "Add change" }));
    expect(screen.getByRole("alert").textContent).toContain("enter the year");
    await fireEvent.change(screen.getByLabelText("Yearly change for spending"), { target: { value: "80" } });
    expect(screen.getByRole("alert").textContent).toContain("from -50 to 50");
    expect(onchange).not.toHaveBeenCalled();
  });

  it("lists changes, previews them and removes one", async () => {
    const onchange = vi.fn();
    render(ChangeOverTime, {
      what: "spending",
      income: false,
      baseCents: 9_000_000,
      firstYear: 2027,
      lastYear: 2060,
      schedule: { growthBp: -100, changes: [{ year: 2035, setCents: 7_000_000, note: "Kids leave home" }] },
      onchange,
    });
    expect(screen.getByText(/2035: becomes \$70,000 a year/)).toBeTruthy();
    expect(screen.getByLabelText("How spending changes")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Remove the 2035 change to spending" }));
    expect(onchange).toHaveBeenLastCalledWith({ growthBp: -100, changes: undefined });
  });
});
