// Golden never shows money the person didn't give it. Every screen is opened on a brand-new,
// empty database (the answers in src/test/empty-db.json, which crates/fin-app/tests/
// empty_screens.rs checks against the real app) and must show no dollar figure other than $0.
// This catches invented figures whether they come from the app (a sample household) or from a
// screen's own code (example goals). A screen that calls a command the fixture lacks fails too:
// add the command to empty_screens.rs and rebuild the fixture. Typical prices or published
// figures offered as choices are marked `data-reference` in the markup and skipped.
import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render } from "@testing-library/svelte";
import type { Component } from "svelte";
import empty from "../test/empty-db.json";
import Overview from "./Overview.svelte";
import NetWorth from "./NetWorth.svelte";
import Transactions from "./Transactions.svelte";
import CashFlowScreen from "./CashFlowScreen.svelte";
import BudgetScreen from "./BudgetScreen.svelte";
import CategoriesScreen from "./CategoriesScreen.svelte";
import RecurringScreen from "./RecurringScreen.svelte";
import InvestmentsScreen from "./InvestmentsScreen.svelte";
import LoansScreen from "./LoansScreen.svelte";
import Reports from "./Reports.svelte";
import EstateDocuments from "./EstateDocuments.svelte";
import GoalsScreen from "./GoalsScreen.svelte";
import Goals from "./Goals.svelte";
import SuggestionsScreen from "./SuggestionsScreen.svelte";
import Banks from "./Banks.svelte";
import Documents from "./Documents.svelte";
import Retirement from "./Retirement.svelte";
import TaxCalculator from "./TaxCalculator.svelte";

/** Commands that hold settings or status, never money; answered here rather than from the app. */
const SETTINGS: Record<string, unknown> = {
  license_status: { state: "trial", daysLeft: 14 },
  inbox_folder: null,
  scanner_choice: null,
  client_log: null,
  recap_notice: null,
};

// jsdom has no ResizeObserver; charts measure their width with one.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

const answers = empty as Record<string, unknown>;
const missing = new Set<string>();
(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
  invoke: async (cmd: string) => {
    if (cmd.startsWith("plugin:")) return 0;
    if (cmd in SETTINGS) return SETTINGS[cmd];
    if (!(cmd in answers)) {
      missing.add(cmd);
      throw new Error(`no empty-database answer for ${cmd}`);
    }
    const a = answers[cmd] as { __error?: string } | null;
    if (a && typeof a === "object" && "__error" in a) throw new Error(a.__error);
    return structuredClone(a);
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
  metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
};
(window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };

/** Any dollar amount that isn't zero: $1, $24,460, -$5, $2.5K. */
const MONEY = /\$\s?(?!0(?:\.0+)?(?![\d.,]))[\d.,]*[1-9]/g;

const SCREENS: [string, Component<Record<string, unknown>>, Record<string, unknown>?][] = [
  ["Overview", Overview as never],
  ["Net worth", NetWorth as never],
  ["Transactions", Transactions as never],
  ["Cash flow", CashFlowScreen as never],
  ["Budget", BudgetScreen as never],
  ["Categories", CategoriesScreen as never],
  ["Recurring", RecurringScreen as never],
  ["Investments", InvestmentsScreen as never],
  ["Loans", LoansScreen as never],
  ["Reports: spending", Reports as never, { tab: "spending" }],
  ["Reports: income", Reports as never, { tab: "income" }],
  ["Reports: cash flow map", Reports as never, { tab: "map" }],
  ["Reports: estate", Reports as never, { tab: "estate" }],
  ["Estate documents", EstateDocuments as never],
  ["Goals: save up", GoalsScreen as never],
  ["Goals: pay down", Goals as never, { tab: "pay_down" }],
  ["Suggestions", SuggestionsScreen as never],
  ["Banks", Banks as never],
  ["Documents", Documents as never],
  ["Retirement", Retirement as never],
  ["Tax", TaxCalculator as never],
];

afterEach(() => cleanup());

describe("no invented figures on an empty database", () => {
  for (const [name, C, props] of SCREENS) {
    it(name, async () => {
      missing.clear();
      const { container } = render(C, { props: props ?? {} });
      // Let every load settle.
      for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 10));
      expect([...missing], "commands missing from src/test/empty-db.json").toEqual([]);
      // Reference figures offered as choices (typical prices on an "add" button, a published
      // guideline) are marked data-reference and are not the person's money.
      const copy = container.cloneNode(true) as HTMLElement;
      copy.querySelectorAll("[data-reference]").forEach((e) => e.remove());
      const text = copy.textContent ?? "";
      expect(text.trim().length, "the screen rendered").toBeGreaterThan(0);
      expect(text.match(MONEY) ?? [], `${name} shows money with no data`).toEqual([]);
    });
  }
});
