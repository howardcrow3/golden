import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Usage, { costLabel, daysBetween, monthsUpTo, rows, series, tokensLabel } from "./Usage.svelte";
import type { AiUsage } from "./api";

afterEach(cleanup);

const zero = { calls: 0, failed: 0, localCalls: 0, cloudCalls: 0, inputTokens: 0, outputTokens: 0, localTokens: 0, cloudTokens: 0, millis: 0, costMicros: 0, credits: 0, estimated: false };
const empty: AiUsage = { from: "2026-11-18", to: "2026-12-17", aiMode: "local", privateMode: true, total: zero, byDay: [], byMonth: [], byFeature: [], byModel: [], recent: [], firstDay: null };

const t = (key: string, engine: string, calls: number, tokens: number, costMicros = 0) => ({ key, engine, calls, failed: 0, inputTokens: tokens, outputTokens: 0, millis: calls * 1000, costMicros, credits: 0, estimated: false });

const busy: AiUsage = {
  ...empty,
  aiMode: "cloud",
  privateMode: false,
  total: { ...zero, calls: 3, localCalls: 1, cloudCalls: 2, inputTokens: 900, outputTokens: 60, millis: 4200, costMicros: 240, credits: 2 },
  byDay: [t("2026-12-16", "cloud", 2, 800, 240), t("2026-12-17", "local", 1, 160)],
  byFeature: [t("assistant", "cloud", 2, 800, 240), t("explain", "local", 1, 160)],
  byModel: [t("haiku", "cloud", 2, 800, 240), t("qwen3-4b", "local", 1, 160)],
  recent: [
    { at: "2026-12-17 09:30:00", feature: "explain", task: "explain", engine: "local", provider: "Built-in model", model: "qwen3-4b", inputTokens: 150, outputTokens: 10, tokensEstimated: false, millis: 2100, ok: true, errorCode: null, costMicros: null, credits: null },
    { at: "2026-12-16 18:02:00", feature: "assistant", task: "whatif", engine: "cloud", provider: "Turtle AI cloud", model: "haiku", inputTokens: 0, outputTokens: 0, tokensEstimated: false, millis: 300, ok: false, errorCode: "OFFLINE", costMicros: null, credits: null },
  ],
  firstDay: "2026-12-16",
};

const answering = (u: AiUsage, log: unknown[] = []) => async (c: string, a?: unknown) => {
  log.push([c, a]);
  return c === "ai_usage" ? u : undefined;
};

describe("Usage", () => {
  it("with no AI use shows zeros, the Private mode note and empty tables with headers", async () => {
    render(Usage, { invoke: answering(empty) });
    expect((await screen.findByTestId("usage-mode")).textContent).toMatch(/Private mode is on.*runs on this computer/);
    expect(screen.getByTestId("tile-calls").textContent).toMatch(/AI calls\s*0/);
    expect(screen.getByTestId("tile-cost").textContent).toMatch(/\$0\.00/);
    expect(screen.getByTestId("usage-empty").textContent).toMatch(/No AI calls in the last 30 days/);
    expect(screen.getByTestId("by-feature").textContent).toMatch(/Feature.*Nothing yet/);
    expect(screen.getByTestId("recent").textContent).toMatch(/No AI calls yet/);
    expect(screen.queryByText("Clear usage history")).toBeNull();
  });

  it("shows totals, features, models and recent calls with where they ran", async () => {
    render(Usage, { invoke: answering(busy) });
    const rowsShown = await screen.findAllByTestId("recent-row");
    expect(rowsShown[0].textContent).toMatch(/Explain results.*Built-in model · qwen3-4b.*150 \/ 10.*2\.1s.*Worked/);
    expect(rowsShown[1].textContent).toMatch(/What-if question.*Turtle AI cloud · haiku.*Couldn't reach it/);
    expect(screen.getByTestId("usage-mode").textContent).toMatch(/Turtle AI cloud/);
    expect(screen.getByTestId("tile-calls").textContent).toMatch(/3.*1 local · 2 cloud/);
    expect(screen.getByTestId("tile-cost").textContent).toMatch(/\$0\.0002.*2 Turtle AI credits/);
    expect(screen.getByTestId("by-feature").textContent).toMatch(/Assistant \(Ask and What if\)/);
    expect(screen.getByTestId("by-model").textContent).toMatch(/haiku \(cloud\)/);
  });

  it("asks for another period and clears the history after confirming", async () => {
    const log: unknown[][] = [];
    render(Usage, { invoke: answering(busy, log) });
    await screen.findAllByTestId("recent-row");
    await fireEvent.click(screen.getByText("12 months"));
    expect(log.some(([c, a]) => c === "ai_usage" && (a as { days: number }).days === 365)).toBe(true);
    await fireEvent.click(screen.getByText("Clear usage history"));
    await fireEvent.click(screen.getByText("Forget it"));
    expect(log.some(([c]) => c === "clear_ai_usage")).toBe(true);
  });
});

describe("usage helpers", () => {
  it("formats tokens and cost", () => {
    expect(tokensLabel(999)).toBe("999");
    expect(tokensLabel(12_345)).toBe("12.3K");
    expect(tokensLabel(2_000_000)).toBe("2M");
    expect(costLabel(0)).toBe("$0.00");
    expect(costLabel(180)).toBe("$0.0002");
    expect(costLabel(40)).toBe("<$0.0001");
    expect(costLabel(1_234_567)).toBe("$1.23");
  });
  it("lists every day and twelve months so quiet periods still show", () => {
    expect(daysBetween("2026-12-30", "2027-01-02")).toEqual(["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"]);
    const m = monthsUpTo("2026-12-17");
    expect(m.length).toBe(12);
    expect(m[0]).toBe("2026-01");
    expect(m[11]).toBe("2026-12");
  });
  it("folds engines into one row per key and splits the chart by engine", () => {
    const r = rows(busy.byFeature.concat([t("explain", "cloud", 1, 40, 10)]));
    const explain = r.find((x) => x.key === "explain")!;
    expect([explain.calls, explain.local, explain.cloud, explain.tokens]).toEqual([2, 1, 1, 200]);
    const s = series(busy.byDay, ["2026-12-16", "2026-12-17"], "calls");
    expect(s).toEqual({ local: [0, 1], cloud: [2, 0] });
    expect(series(busy.byDay, ["2026-12-16"], "tokens").cloud).toEqual([800]);
  });
});
