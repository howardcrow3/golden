import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet, type Component } from "svelte";
import List from "../turtlebox/TbCardList.svelte";
import Icon from "../turtlebox/TbIcon.svelte";
import type { CardGroup } from "../turtlebox/tb-cards";
import { iconFor } from "../turtlebox/tb-icon";

// jsdom has no Web Animations, which Svelte's slide and flip use: finish them at once.
Element.prototype.animate ??= function () {
  const a = { onfinish: null as null | (() => void), cancel() {}, finish() {}, play() {}, pause() {}, currentTime: 0, finished: Promise.resolve() };
  queueMicrotask(() => a.onfinish?.());
  return a as unknown as Animation;
};

afterEach(() => {
  cleanup();
  localStorage.clear();
});
const TbCardList = List as unknown as Component<Record<string, unknown>>;

const groups: CardGroup[] = [
  {
    key: "cards", title: "Credit cards", total: "$6,842", items: [
      { key: 1, title: "Chase Sapphire", details: ["22.99% APR", "$90 min"], amount: "$4,210", chip: { label: "Pay first", tone: "accent" }, progress: { value: 0.35, label: "35% paid" } },
      { key: 2, title: "Citi Double Cash", amount: "$2,632" },
    ],
  },
  { key: "empty", title: "Mortgage", items: [], emptyText: "No mortgage yet." },
];

describe("TbCardList", () => {
  it("draws groups with counts, totals and cards", () => {
    render(TbCardList, { groups, label: "Loans", noun: "debt" });
    const region = screen.getByRole("region", { name: "Loans" });
    expect(within(region).getByText("2 debts")).toBeTruthy();
    expect(within(region).getByText("$6,842")).toBeTruthy();
    expect(within(region).getByText("Chase Sapphire")).toBeTruthy();
    expect(within(region).getByText("Pay first")).toBeTruthy();
    expect(screen.getByText("No mortgage yet.")).toBeTruthy();
  });

  it("shows progress as a labelled progressbar", () => {
    render(TbCardList, { groups, label: "Loans" });
    const bar = screen.getByRole("progressbar", { name: "Chase Sapphire progress" });
    expect(bar.getAttribute("aria-valuenow")).toBe("35");
    expect(bar.getAttribute("aria-valuetext")).toBe("35% paid");
  });

  it("opens a card with onopen, naming the whole row", async () => {
    const onopen = vi.fn();
    render(TbCardList, { groups, label: "Loans", onopen });
    await fireEvent.click(screen.getByRole("button", { name: "Chase Sapphire, 22.99% APR, $90 min, $4,210, Pay first, 35% paid" }));
    expect(onopen).toHaveBeenCalledWith(groups[0].items[0]);
  });

  it("opens detail in place with a detail snippet", async () => {
    const detail = createRawSnippet((item: () => { title: string }) => ({ render: () => `<p>Terms for ${item().title}</p>` }));
    render(TbCardList, { groups, label: "Loans", detail });
    const hit = screen.getByRole("button", { name: /^Citi Double Cash/ });
    expect(hit.getAttribute("aria-expanded")).toBe("false");
    await fireEvent.click(hit);
    expect(screen.getByText("Terms for Citi Double Cash")).toBeTruthy();
    expect(hit.getAttribute("aria-expanded")).toBe("true");
  });

  it("collapses a group and remembers it", async () => {
    render(TbCardList, { groups, label: "Loans", storageKey: "t.cards" });
    const toggle = screen.getByRole("button", { name: /Credit cards/ });
    await fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(JSON.parse(localStorage.getItem("t.cards")!).closed).toEqual(["cards"]);
  });

  it("explains an empty list", () => {
    render(TbCardList, { groups: [], label: "Loans", emptyTitle: "No debts", emptyBody: "Import a statement." });
    expect(screen.getByRole("status").textContent).toContain("No debts");
  });
});

describe("TbIcon", () => {
  it("is hidden without a label and named with one", () => {
    const { container } = render(Icon as unknown as Component<Record<string, unknown>>, { name: "bank", weight: "duotone" });
    const svg = container.querySelector("svg")!;
    expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(svg.querySelector(".tb-icon-duo")).toBeTruthy();
    cleanup();
    render(Icon as unknown as Component<Record<string, unknown>>, { name: "bank", label: "Bank" });
    expect(screen.getByRole("img", { name: "Bank" })).toBeTruthy();
  });
  it("maps kinds to one picture", () => {
    expect(iconFor("Savings")).toBe("piggy-bank");
    expect(iconFor("mortgage")).toBe("house-line");
  });
});
