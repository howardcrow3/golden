import { beforeEach, describe, expect, it, vi } from "vitest";
import { loadDashboard, saveDashboard } from "./dashboardStore";
import { defaultLayout, setShown } from "./dashboard";

beforeEach(() => localStorage.clear());

describe("dashboard store", () => {
  it("loads the saved layout from the database", async () => {
    const saved = setShown(defaultLayout(), "goals", false);
    const invoke = vi.fn(async () => saved);
    const l = await loadDashboard(invoke);
    expect(invoke).toHaveBeenCalledWith("dashboard_layout");
    expect(l.widgets.find((w) => w.key === "goals")!.hidden).toBe(true);
  });

  it("carries the old card list over once, then saving clears it", async () => {
    localStorage.setItem("golden.overview.layout", JSON.stringify({ order: ["next", "recap"], hidden: [] }));
    const invoke = vi.fn(async () => ({ version: 0, widgets: [] }));
    const l = await loadDashboard(invoke);
    expect(l.widgets[0].key).toBe("next");
    await saveDashboard(l, invoke);
    expect(invoke).toHaveBeenLastCalledWith("save_dashboard_layout", { layout: l });
    expect(localStorage.getItem("golden.overview.layout")).toBeNull();
  });

  it("falls back to the defaults when the database can't be read", async () => {
    const l = await loadDashboard(async () => { throw new Error("locked"); });
    expect(l).toEqual(defaultLayout());
  });
});
