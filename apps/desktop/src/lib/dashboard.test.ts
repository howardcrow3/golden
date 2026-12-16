import { describe, expect, it } from "vitest";
import { WIDGETS, columnOf, defaultLayout, fromOldLayout, moveTo, normalize, nudge, setSetting, setShown, setting } from "./dashboard";

const keys = (ws: { key: string }[]) => ws.map((w) => w.key);

describe("dashboard layout", () => {
  it("defaults put each widget in its column, on or off", () => {
    const l = defaultLayout();
    expect(keys(columnOf(l, 0))).toEqual(WIDGETS.filter((w) => w.column === 0 && w.on).map((w) => w.key));
    expect(keys(columnOf(l, 1, true))).toEqual(WIDGETS.filter((w) => w.column === 1).map((w) => w.key));
    expect(columnOf(l, 0)[0].key).toBe("recap");
  });

  it("normalize drops unknown widgets and bad settings, adds new ones, keeps one of each", () => {
    const l = normalize({ widgets: [
      { key: "goals", column: 0, hidden: false, settings: { x: "1" } },
      { key: "gone", column: 1, hidden: false, settings: {} },
      { key: "goals", column: 1, hidden: true, settings: {} },
      { key: "net-worth", column: 1, hidden: false, settings: { range: "5y" } },
    ] });
    expect(l.widgets[0]).toEqual({ key: "goals", column: 0, hidden: false, settings: {} });
    expect(l.widgets.filter((w) => w.key === "goals")).toHaveLength(1);
    expect(l.widgets.some((w) => w.key === "gone")).toBe(false);
    expect(setting(l, "net-worth", "range")).toBe("1y");
    expect(l.widgets).toHaveLength(WIDGETS.length);
    expect(normalize(null)).toEqual(defaultLayout());
    expect(normalize({ widgets: [] })).toEqual(defaultLayout());
  });

  it("moves within a column and across columns", () => {
    let l = defaultLayout();
    const left = keys(columnOf(l, 0, true));
    l = moveTo(l, left[2], 0, 0);
    expect(keys(columnOf(l, 0, true))[0]).toBe(left[2]);
    l = moveTo(l, "goals", 0, 1);
    expect(keys(columnOf(l, 0, true))[1]).toBe("goals");
    expect(keys(columnOf(l, 1, true))).not.toContain("goals");
    l = moveTo(l, "recap", 1, 99);
    expect(keys(columnOf(l, 1, true)).at(-1)).toBe("recap");
    expect(moveTo(l, "nope", 0, 0)).toBe(l);
    // Moving a widget onto its own place changes nothing.
    const at = keys(columnOf(l, 1, true)).indexOf("budget");
    expect(moveTo(l, "budget", 1, at)).toBe(l);
  });

  it("nudges with the keyboard and stops at the edges", () => {
    let l = defaultLayout();
    expect(nudge(l, "recap", "up")).toBe(l);
    expect(nudge(l, "recap", "left")).toBe(l);
    l = nudge(l, "recap", "down");
    expect(keys(columnOf(l, 0, true))[1]).toBe("recap");
    l = nudge(l, "recap", "right");
    expect(keys(columnOf(l, 1, true))[1]).toBe("recap");
  });

  it("shows, hides and keeps per-widget settings", () => {
    let l = setShown(defaultLayout(), "suggestions", true);
    expect(keys(columnOf(l, 1))).toContain("suggestions");
    l = setShown(l, "goals", false);
    expect(keys(columnOf(l, 1))).not.toContain("goals");
    l = setSetting(l, "net-worth", "range", "3m");
    expect(setting(l, "net-worth", "range")).toBe("3m");
    expect(setSetting(l, "net-worth", "range", "10y")).toBe(l);
    expect(setSetting(l, "goals", "range", "3m")).toBe(l);
  });

  it("carries over the old single-column card list", () => {
    const l = normalize(fromOldLayout({ order: ["next", "recap", "zzz"], hidden: ["recap"] }));
    expect(l.widgets[0]).toMatchObject({ key: "next", hidden: false });
    expect(l.widgets[1]).toMatchObject({ key: "recap", hidden: true });
    expect(fromOldLayout(null)).toBeNull();
    expect(fromOldLayout({ order: "x" })).toBeNull();
  });
});
