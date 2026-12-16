import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import Overview from "./Overview.svelte";
import { defaultLayout, setSetting, setShown, type DashboardLayout } from "./dashboard";

beforeEach(() => localStorage.clear());
afterEach(cleanup);

function fake(saved: DashboardLayout | null, extra: Record<string, unknown> = {}) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === "dashboard_layout") return saved ?? { version: 0, widgets: [] };
    if (cmd === "save_dashboard_layout") return args?.layout;
    if (cmd in extra) return extra[cmd];
    if (cmd === "business_enabled") return false;
    throw new Error("not in this test");
  });
  return { invoke, calls };
}

const order = () => [...document.querySelectorAll<HTMLElement>("[data-widget]")].map((e) => e.dataset.widget);

describe("Overview dashboard", () => {
  it("lays out the default widgets in two columns", async () => {
    const { invoke } = fake(null);
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    const cols = document.querySelectorAll("[data-column]");
    expect(cols).toHaveLength(2);
    expect(order()).toContain("spending");
    expect(order()).toContain("budget");
    expect(order()).not.toContain("suggestions");
  });

  it("follows the saved layout, columns and hidden widgets", async () => {
    let l = setShown(defaultLayout(), "spending", false);
    l = { ...l, widgets: l.widgets.map((w) => (w.key === "goals" ? { ...w, column: 0 as const } : w)) };
    const { invoke } = fake(l);
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    expect(order()).not.toContain("spending");
    const left = document.querySelector('[data-column="0"]')!;
    expect(left.querySelector('[data-widget="goals"]')).not.toBeNull();
  });

  it("turns widgets on and off in Customize dashboard and saves", async () => {
    const { invoke, calls } = fake(null);
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    await fireEvent.click(screen.getByTestId("customize-open"));
    const dlg = screen.getByRole("dialog", { name: "Customize dashboard" });
    await fireEvent.click(within(dlg).getByRole("switch", { name: "Show Suggestions" }));
    await waitFor(() => expect(order()).toContain("suggestions"));
    const saved = calls.filter((c) => c.cmd === "save_dashboard_layout").at(-1)!.args!.layout as DashboardLayout;
    expect(saved.widgets.find((w) => w.key === "suggestions")!.hidden).toBe(false);
    await fireEvent.click(within(dlg).getByRole("switch", { name: "Show Goals" }));
    await waitFor(() => expect(order()).not.toContain("goals"));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("moves a widget with the keyboard, across columns too", async () => {
    const { invoke } = fake(null);
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    await fireEvent.click(screen.getByTestId("customize-open"));
    const grip = screen.getByRole("button", { name: /^Move Budget/ });
    await fireEvent.keyDown(grip, { key: "ArrowLeft" });
    await waitFor(() => expect(document.querySelector('[data-column="0"] [data-widget="budget"]')).not.toBeNull());
    expect(screen.getByText(/Budget: left column, position/)).toBeTruthy();
  });

  it("resets to the default layout", async () => {
    const { invoke } = fake(setShown(defaultLayout(), "recap", false));
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    expect(order()).not.toContain("recap");
    await fireEvent.click(screen.getByTestId("customize-open"));
    await fireEvent.click(screen.getByRole("button", { name: "Reset to default" }));
    await waitFor(() => expect(order()[0]).toBe("recap"));
  });

  it("keeps the net worth range with the dashboard", async () => {
    const series = { grain: "month", assetClasses: [], debtClasses: [], periods: [], accounts: [], firstDay: null, owners: [], business: false };
    const { invoke, calls } = fake(setSetting(defaultLayout(), "net-worth", "range", "3m"), { net_worth_series: series });
    render(Overview, { invoke });
    const pick = await screen.findByRole("combobox", { name: "Net worth range" });
    expect((pick as HTMLSelectElement).value).toBe("3m");
    await waitFor(() => expect(calls.some((c) => c.cmd === "net_worth_series" && c.args?.grain === "week" && c.args?.periods === 13)).toBe(true));
    await fireEvent.change(pick, { target: { value: "all" } });
    await waitFor(() => expect(calls.some((c) => c.cmd === "net_worth_series" && c.args?.periods === 0)).toBe(true));
    const saved = calls.filter((c) => c.cmd === "save_dashboard_layout").at(-1)!.args!.layout as DashboardLayout;
    expect(saved.widgets.find((w) => w.key === "net-worth")!.settings.range).toBe("all");
  });

  it("says so when every widget is off", async () => {
    const all = defaultLayout();
    const { invoke } = fake({ ...all, widgets: all.widgets.map((w) => ({ ...w, hidden: true })) });
    render(Overview, { invoke });
    expect(await screen.findByText(/Every widget is turned off/)).toBeTruthy();
  });

  it("drags a widget into the other column", async () => {
    const { invoke } = fake(null);
    render(Overview, { invoke });
    await screen.findByTestId("dashboard");
    await fireEvent.click(screen.getByTestId("customize-open"));
    const spy = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const el = this as HTMLElement;
      const box = (left: number, top: number, w: number, h: number) => ({ left, top, right: left + w, bottom: top + h, width: w, height: h, x: left, y: top, toJSON: () => ({}) }) as DOMRect;
      if (el.tagName === "UL") return box(el.getAttribute("aria-label") === "Left column" ? 0 : 450, 0, 400, 600);
      if (el.dataset.key) {
        const ul = el.closest("ul")!;
        const i = [...ul.querySelectorAll("[data-key]")].indexOf(el);
        return box(ul.getAttribute("aria-label") === "Left column" ? 0 : 450, i * 40, 400, 40);
      }
      return box(0, 0, 0, 0);
    });
    const dlg = screen.getByRole("dialog");
    await fireEvent.pointerDown(screen.getByRole("button", { name: /^Move Goals/ }), { button: 0, pointerId: 1 });
    // jsdom has no PointerEvent; a MouseEvent of that type carries the position.
    const at = (type: string) => new MouseEvent(type, { clientX: 100, clientY: 5, bubbles: true });
    await fireEvent(dlg, at("pointermove"));
    expect(dlg.querySelector("li.gap")).not.toBeNull();
    expect(dlg.querySelector('ul[aria-label="Left column"] > li')!.classList.contains("gap")).toBe(true);
    await fireEvent(dlg, at("pointerup"));
    spy.mockRestore();
    await waitFor(() => expect(document.querySelector('[data-column="0"] .slot')?.getAttribute("data-widget")).toBe("goals"));
  });
});
