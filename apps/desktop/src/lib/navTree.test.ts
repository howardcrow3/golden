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

describe("side nav during setup", () => {
  it("locks screens a stage hasn't opened, says which stage opens them, and hides setup once done", async () => {
    const ongo = vi.fn();
    const { unmount } = render(SideNav, { page: "Set up Golden", stage: 1, ongo });
    // A section with nothing open yet folds into one locked row.
    const money = screen.getByRole("button", { name: /Money, locked/ }) as HTMLButtonElement;
    expect(money.disabled).toBe(true);
    expect(money.title).toBe("Opens after stage 1");
    expect((screen.getByRole("button", { name: /Plan, locked/ }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("button", { name: /Overview, locked/ }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Documents" }));
    expect(ongo).toHaveBeenCalledWith({ label: "Documents", page: "Documents" });
    unmount();
    // Part of a section open: the rest of it shows locked, saying which stage opens it.
    const second = render(SideNav, { page: "Set up Golden", stage: 2, ongo });
    const budget = screen.getByRole("button", { name: /Budget, locked/ }) as HTMLButtonElement;
    expect(budget.disabled).toBe(true);
    expect(budget.title).toBe("Opens after stage 2, Tidy what came in");
    second.unmount();
    // Skipped with things left to answer: every screen opens and Set up Golden stays.
    const skipped = render(SideNav, { page: "Overview", stage: 4, setup: true, ongo });
    expect(screen.getByRole("button", { name: "Set up Golden" })).toBeTruthy();
    expect(document.querySelector("[data-locked]")).toBeNull();
    skipped.unmount();
    // Done with setup: it leaves the sidebar.
    render(SideNav, { page: "Overview", stage: 4, setup: false, ongo });
    expect(screen.queryByRole("button", { name: "Set up Golden" })).toBeNull();
  });
  it("marks screens the last stage opened as New until visited", async () => {
    const ongo = vi.fn();
    render(SideNav, { page: "Set up Golden", stage: 2, ongo });
    const nw = screen.getByRole("button", { name: /^Net worth/ });
    expect(nw.textContent).toContain("New");
    await fireEvent.click(nw);
    expect(screen.getByRole("button", { name: /^Net worth/ }).textContent).not.toContain("New");
  });
});
