import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import GlidePath from "./GlidePath.svelte";
import type { GlideRow, GlideView } from "./api";

afterEach(cleanup);

const row: GlideRow = { on: false, startStockBp: 9000, endStockBp: 4000, startAge: 45, endAge: 75 };
const outcome = (s: number) => ({ successRate: s, p50Cents: 120_000_000, finalCents: 90_000_000, lifetimeTaxesCents: 40_000_000, depletedYear: null });
function view(over: Partial<GlideView> = {}): GlideView {
  return {
    glide: row,
    assumed: true,
    classes: { stockReturn: 0.05, stockVolatility: 0.17, bondReturn: 0.015, bondVolatility: 0.06, correlation: 0.1 },
    planReturn: 0.04,
    planVolatility: 0.11,
    years: [
      { year: 2026, age: 50, stockShare: 0.82, expectedReturn: 0.047, volatility: 0.15 },
      { year: 2027, age: 51, stockShare: 0.8, expectedReturn: 0.046, volatility: 0.145 },
    ],
    fixed: outcome(0.82),
    glided: outcome(0.86),
    example: true,
    ...over,
  };
}

describe("GlidePath", () => {
  it("shows the standard path as an assumption with both outcomes", async () => {
    const invoke = vi.fn(async () => view());
    render(GlidePath, { invoke });
    await waitFor(() => expect(screen.getByTestId("glide-assumed").textContent).toContain("90%"));
    expect(invoke).toHaveBeenCalledWith("glide_path", { glide: null });
    expect((screen.getByLabelText("Stocks now percent") as HTMLInputElement).value).toBe("90");
    const t = screen.getByTestId("glide-compare").textContent ?? "";
    expect(t).toContain("82%");
    expect(t).toContain("86%");
    expect(t).toContain("+4 points");
  });

  it("previews an edit, then uses it in the plan", async () => {
    const calls: [string, unknown][] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "save_glide_path") return null;
      return view({ assumed: false, glide: { ...row, startStockBp: 8000 } });
    });
    const onchange = vi.fn();
    const props = $state({ invoke, onchange, glide: undefined as GlideRow | undefined });
    render(GlidePath, { props });
    await waitFor(() => screen.getByTestId("glide-compare"));
    await fireEvent.input(screen.getByLabelText("Stocks now percent"), { target: { value: "80" } });
    await fireEvent.click(screen.getByText("Show"));
    await waitFor(() => expect(calls.some(([c, a]) => c === "glide_path" && (a as { glide: GlideRow | null }).glide?.startStockBp === 8000)).toBe(true));
    await fireEvent.click(screen.getByText("Use this glide path in my plan"));
    await waitFor(() => expect(onchange).toHaveBeenCalled());
    expect(props.glide).toEqual({ on: true, startStockBp: 8000, endStockBp: 4000, startAge: 45, endAge: 75 });
    expect(screen.getByTestId("glide-in-use")).toBeTruthy();
  });

  it("refuses shares over 100 percent", async () => {
    render(GlidePath, { invoke: async () => view() });
    await waitFor(() => screen.getByTestId("glide-compare"));
    await fireEvent.input(screen.getByLabelText("Stocks at the end percent"), { target: { value: "140" } });
    await fireEvent.click(screen.getByText("Show"));
    expect(screen.getByRole("alert").textContent).toContain("0 to 100");
  });
});
