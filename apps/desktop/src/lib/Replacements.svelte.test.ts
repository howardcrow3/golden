import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Replacements from "./Replacements.svelte";
import type { ReplacementRow } from "./api";
import { nextYear, occurrences } from "./replacements";

afterEach(cleanup);

describe("replacement schedule", () => {
  const car: ReplacementRow = { label: "Car", cents: 3_500_000, everyYears: 8, firstYear: 2028 };
  it("repeats until the plan ends or the end age", () => {
    expect(occurrences(car, 2026, 1981).map((o) => o.year)).toEqual([2028, 2036, 2044, 2052, 2060, 2068, 2076]);
    expect(occurrences({ ...car, endAge: 60 }, 2026, 1981).map((o) => o.year)).toEqual([2028, 2036]);
    expect(occurrences({ ...car, off: true }, 2026, 1981)).toEqual([]);
  });
  it("defaults the next purchase to one cycle from now and rolls a past year forward", () => {
    expect(nextYear({ ...car, firstYear: undefined }, 2026)).toBe(2034);
    expect(nextYear({ ...car, firstYear: 2020 }, 2026)).toBe(2028);
  });
  it("grows above inflation when asked", () => {
    const o = occurrences({ ...car, growthBp: 200 }, 2026, 1981);
    expect(o[0].cents).toBe(Math.round(3_500_000 * 1.02 ** 2));
  });
});

describe("Replacements", () => {
  it("adds a common item in one click, edits it, switches it off and removes it", async () => {
    const props = $state({ items: [] as ReplacementRow[], thisYear: 2026, firstBirthYear: 1981 });
    render(Replacements, { props });
    expect(screen.getByText(/None yet/)).toBeTruthy();
    await fireEvent.click(screen.getByLabelText("Add Replace the car"));
    expect(props.items).toEqual([{ label: "Replace the car", cents: 3_500_000, everyYears: 8 }]);
    expect(screen.queryByLabelText("Add Replace the car")).toBeNull();
    await fireEvent.change(screen.getByLabelText("Replace the car every how many years"), { target: { value: "10" } });
    expect(props.items[0].everyYears).toBe(10);
    await fireEvent.change(screen.getByLabelText("Replace the car next purchase year"), { target: { value: "2027" } });
    expect(props.items[0].firstYear).toBe(2027);
    await fireEvent.change(screen.getByLabelText("Replace the car growth above inflation"), { target: { value: "1%" } });
    expect(props.items[0].growthBp).toBe(100);
    expect(screen.getByTestId("replacements-total").textContent).toContain("over the plan");
    await fireEvent.click(screen.getByLabelText("Count Replace the car in the plan"));
    expect(props.items[0].off).toBe(true);
    await fireEvent.click(screen.getByLabelText("Remove Replace the car"));
    expect(props.items).toEqual([]);
  });

  it("adds a custom item and refuses bad input", async () => {
    const props = $state({ items: [] as ReplacementRow[], thisYear: 2026, firstBirthYear: 1981 });
    render(Replacements, { props });
    await fireEvent.keyDown(screen.getByLabelText("Recurring purchase name"), { key: "Enter" });
    expect(screen.getByRole("alert").textContent).toContain("Name it");
    await fireEvent.input(screen.getByLabelText("Recurring purchase name"), { target: { value: "Boat" } });
    await fireEvent.input(screen.getByLabelText("Recurring purchase cost"), { target: { value: "20,000" } });
    await fireEvent.input(screen.getByLabelText("Recurring purchase every how many years"), { target: { value: "0" } });
    await fireEvent.keyDown(screen.getByLabelText("Recurring purchase name"), { key: "Enter" });
    expect(screen.getByRole("alert").textContent).toContain("how often");
    await fireEvent.input(screen.getByLabelText("Recurring purchase every how many years"), { target: { value: "12" } });
    await fireEvent.keyDown(screen.getByLabelText("Recurring purchase name"), { key: "Enter" });
    expect(props.items).toEqual([{ label: "Boat", cents: 2_000_000, everyYears: 12 }]);
  });
});
