import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { NAV, PAGES, defaultTab, isCurrent, isPage, loadClosed, saveClosed, sectionOf, toggleSection } from "./navTree";
import SideNav from "./SideNav.svelte";

beforeEach(() => localStorage.clear());
// jsdom has no Web Animations; the fold transition only needs the call to exist.
if (!Element.prototype.animate)
  Element.prototype.animate = function () {
    const a = { cancel() {}, finish() {}, onfinish: null as null | (() => void) };
    queueMicrotask(() => a.onfinish?.());
    return a as unknown as Animation;
  };
afterEach(cleanup);

describe("nav tree", () => {
  it("lists every screen exactly once", () => {
    const items = NAV.flatMap((e) => (e.kind === "page" ? [e.item] : e.items));
    expect(new Set(items.map((i) => i.page))).toEqual(new Set(PAGES));
    const plain = items.filter((i) => i.tab === undefined).map((i) => i.page);
    expect(new Set(plain).size).toBe(plain.length);
    const labels = items.map((i) => i.label);
    expect(new Set(labels).size).toBe(labels.length);
  });
  it("opens a tabbed screen on its first tab", () => {
    expect(defaultTab("Reports")).toBe("spending");
    expect(defaultTab("Budget")).toBe("");
  });
  it("finds the section that holds a screen", () => {
    expect(sectionOf("Budget")).toBe("money");
    expect(sectionOf("What if")).toBe("plan");
    expect(sectionOf("Banks")).toBe("files");
    expect(sectionOf("Overview")).toBeNull();
    expect(isPage("Loans")).toBe(true);
    expect(isPage("Nope")).toBe(false);
  });
  it("matches tabbed items by tab", () => {
    expect(isCurrent({ label: "A", page: "Budget" }, "Budget", "")).toBe(true);
    expect(isCurrent({ label: "A", page: "Budget", tab: "x" }, "Budget", "y")).toBe(false);
    expect(isCurrent({ label: "A", page: "Budget", tab: "x" }, "Budget", "x")).toBe(true);
  });
  it("remembers folded sections", () => {
    expect(loadClosed()).toEqual([]);
    saveClosed(toggleSection([], "plan"));
    expect(loadClosed()).toEqual(["plan"]);
    expect(toggleSection(["plan"], "plan")).toEqual([]);
    localStorage.setItem("golden.nav.closed", "{bad");
    expect(loadClosed()).toEqual([]);
  });
});

describe("side nav", () => {
  it("folds a section and keeps the open screen's section open", async () => {
    const ongo = vi.fn();
    render(SideNav, { page: "Budget", ongo });
    const plan = screen.getByRole("button", { name: "Plan" });
    expect(plan.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(plan);
    expect(plan.getAttribute("aria-expanded")).toBe("false");
    expect(loadClosed()).toEqual(["plan"]);
    const money = screen.getByRole("button", { name: "Money" });
    await fireEvent.click(money);
    expect(money.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByRole("button", { name: "Budget" }).getAttribute("aria-current")).toBe("page");
    await fireEvent.click(screen.getByRole("button", { name: "Loans" }));
    expect(ongo).toHaveBeenCalledWith({ label: "Loans", page: "Loans" });
  });
});
