import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import PlannedEvents from "./PlannedEvents.svelte";
import type { EventRow } from "./api";

afterEach(cleanup);

describe("PlannedEvents", () => {
  it("adds a cost and money in, switches one off, and removes one", async () => {
    const props = $state({ events: [{ label: "Roof", year: 2028, cents: 2_500_000 }] as EventRow[], thisYear: 2026 });
    render(PlannedEvents, { props });
    expect(screen.getByText("Roof")).toBeTruthy();
    await fireEvent.input(screen.getByLabelText("Event name"), { target: { value: "Inheritance" } });
    await fireEvent.input(screen.getByLabelText("Event year"), { target: { value: "2031" } });
    await fireEvent.change(screen.getByLabelText("Event kind"), { target: { value: "in" } });
    await fireEvent.input(screen.getByLabelText("Event amount"), { target: { value: "50,000" } });
    await fireEvent.keyDown(screen.getByLabelText("Event name"), { key: "Enter" });
    expect(props.events[1]).toEqual({ label: "Inheritance", year: 2031, cents: -5_000_000 });
    await fireEvent.click(screen.getByLabelText("Count Roof in the plan"));
    expect(props.events[0].off).toBe(true);
    await fireEvent.click(screen.getByLabelText("Remove Inheritance"));
    expect(props.events.length).toBe(1);
  });

  it("refuses an event without a name, a good year or an amount", async () => {
    render(PlannedEvents, { props: { events: [], thisYear: 2026 } });
    await fireEvent.keyDown(screen.getByLabelText("Event name"), { key: "Enter" });
    expect(screen.getByRole("alert").textContent).toContain("Name it");
    await fireEvent.input(screen.getByLabelText("Event name"), { target: { value: "Car" } });
    await fireEvent.input(screen.getByLabelText("Event year"), { target: { value: "1999" } });
    await fireEvent.keyDown(screen.getByLabelText("Event name"), { key: "Enter" });
    expect(screen.getByRole("alert").textContent).toContain("from 2026");
  });

  it("pays a cost from a chosen account, and back to the usual order", async () => {
    const props = $state({ events: [{ label: "Roof", year: 2028, cents: 2_500_000 }, { label: "Gift", year: 2030, cents: -100_000 }] as EventRow[], thisYear: 2026 });
    render(PlannedEvents, { props });
    // Money coming in has no source to pick.
    expect(screen.queryByLabelText("Pay Gift from")).toBeNull();
    await fireEvent.change(screen.getByLabelText("Pay Roof from"), { target: { value: "roth" } });
    expect(props.events[0].payFrom).toBe("roth");
    await fireEvent.change(screen.getByLabelText("Pay Roof from"), { target: { value: "" } });
    expect(props.events[0]).toEqual({ label: "Roof", year: 2028, cents: 2_500_000 });
  });
});
