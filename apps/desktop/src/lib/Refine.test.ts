import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Refine from "./Refine.svelte";

afterEach(cleanup);

const item = (key: string, label: string, status: string, pickKey?: string) => ({ key, area: "market", label, value: "v", why: "because", status, ...(pickKey ? { pickKey } : {}) });
const data = {
  example: false,
  toReview: 2,
  items: [item("assumption:real_return", "Investment return after inflation", "assumed", "real_return"), item("health", "Healthcare costs", "assumed"), item("withdrawal_order", "Which accounts first", "yours")],
};
const assumptions = [{ key: "real_return", active: "Historical", picked: false, options: [{ label: "Cautious", value: 0.02, likelihood: 0.25, probability: 0.25, source: "" }, { label: "Historical", value: 0.04, likelihood: 0.5, probability: 0.5, source: "" }] }];

function fake(over: Record<string, () => unknown> = {}) {
  return vi.fn(async (c: string) => {
    if (over[c]) return over[c]();
    if (c === "refine_plan") return data;
    if (c === "assumptions") return assumptions;
    if (c === "keep_assumption") return { ...data, toReview: 1, items: [data.items[0], { ...data.items[1], status: "kept" }, data.items[2]] };
    if (c === "keep_all_assumptions") return { ...data, toReview: 0, items: data.items.map((i) => ({ ...i, status: i.status === "assumed" ? "kept" : i.status })) };
    return undefined;
  });
}

describe("Refine", () => {
  it("lists only what needs a look until asked for everything", async () => {
    render(Refine, { invoke: fake() });
    expect(await screen.findAllByTestId("refine-item")).toHaveLength(2);
    expect(screen.getByText(/filled in 2 values/)).toBeTruthy();
    await fireEvent.click(screen.getByText(/Show everything/));
    expect(screen.getAllByTestId("refine-item")).toHaveLength(3);
    expect(screen.getByText("Yours")).toBeTruthy();
  });

  it("keeps one value", async () => {
    const invoke = fake();
    render(Refine, { invoke });
    await fireEvent.click(await screen.findByLabelText("Keep Healthcare costs"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("keep_assumption", { key: "health" }));
    await waitFor(() => expect(screen.getAllByTestId("refine-item")).toHaveLength(1));
  });

  it("keeps everything at once", async () => {
    const invoke = fake();
    render(Refine, { invoke });
    await fireEvent.click(await screen.findByText("Keep all 2"));
    expect(await screen.findByTestId("refine-done")).toBeTruthy();
  });

  it("changes an assumption by picking another option", async () => {
    const invoke = fake();
    const onpick = vi.fn();
    render(Refine, { invoke, onpick });
    await fireEvent.click(await screen.findByLabelText("Change Investment return after inflation"));
    await fireEvent.click(await screen.findByText(/Cautious · 25% likely/));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_pick", { key: "real_return", label: "Cautious" }));
    expect(onpick).toHaveBeenCalledWith("real_return", "Cautious");
  });

  it("warns while the plan still shows example figures", async () => {
    render(Refine, { invoke: fake({ refine_plan: () => ({ ...data, example: true }) }) });
    expect(await screen.findByText(/example figures/)).toBeTruthy();
  });
});
