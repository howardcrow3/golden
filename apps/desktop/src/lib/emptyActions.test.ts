// Every action an empty state or hint names must be something the person can click
// (Howard, 2026-12-17: "Import a statement, connect a bank, or add one by hand" had only
// the last one as a link). Unit tests for the links, plus a sweep of every screen's markup.
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { goTo, NAVIGATE_EVENT, settingsTab } from "./goTo";
import { closeAddPicker, picker } from "./addPickerState.svelte";
import Transactions from "./Transactions.svelte";
import LoansScreen from "./LoansScreen.svelte";
import App from "../App.svelte";

afterEach(() => {
  cleanup();
  closeAddPicker();
});

function listen() {
  const seen: string[] = [];
  const fn = (e: Event) => seen.push(String((e as CustomEvent).detail));
  window.addEventListener(NAVIGATE_EVENT, fn);
  return { seen, stop: () => window.removeEventListener(NAVIGATE_EVENT, fn) };
}

describe("goTo", () => {
  it("sends screens and Settings tabs to the app, and opens the Add pickers itself", () => {
    const l = listen();
    goTo("Documents");
    goTo("Settings > Family");
    goTo("Add debt");
    l.stop();
    expect(l.seen).toEqual(["Documents", "Settings > Family"]);
    expect(picker.open).toBe("debt");
    goTo("Add account");
    expect(picker.open).toBe("asset");
  });

  it("reads a Settings tab out of a target", () => {
    expect(settingsTab("Settings > Licence")).toBe("Licence");
    expect(settingsTab("Banks")).toBeNull();
  });
});

describe("the app follows a link", () => {
  it("opens a Settings tab, and a screen link from Settings closes Settings", async () => {
    render(App);
    goTo("Settings > Family");
    const dlg = await screen.findByRole("dialog");
    expect(dlg.textContent).toContain("Family");
    goTo("Banks");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(await screen.findByRole("heading", { level: 1, name: /Banks/ })).toBeTruthy();
  });
});

describe("Transactions empty state", () => {
  it("makes import, connect and the blank row all work", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "transactions" ? [] : cmd === "category_choices" ? [] : undefined));
    render(Transactions, { invoke });
    const empty = await screen.findByTestId("empty");
    const l = listen();
    await fireEvent.click(empty.querySelector('[data-goto="Documents"]')!);
    await fireEvent.click(empty.querySelector('[data-goto="Banks"]')!);
    l.stop();
    expect(l.seen).toEqual(["Documents", "Banks"]);
    const byHand = [...empty.querySelectorAll("button")].find((b) => b.textContent === "type one into the blank row above")!;
    await fireEvent.click(byHand);
    expect(document.activeElement).toBe(screen.getByTestId("blank-payee"));
    expect(empty.querySelectorAll("button").length).toBe(3);
  });
});

describe("screen hints", () => {
  it("Loans shows a button for each step its hint names", async () => {
    const invoke = vi.fn(async () => undefined);
    render(LoansScreen, { invoke });
    const hint = await screen.findByTestId("screen-empty");
    const l = listen();
    await fireEvent.click(hint.querySelector('[data-goto="Documents"]')!);
    l.stop();
    expect(l.seen).toEqual(["Documents"]);
    await fireEvent.click(hint.querySelector('[data-goto="Add debt"]')!);
    expect(picker.open).toBe("debt");
  });

});

// The sweep: in each screen's markup, text outside a button or link must not tell the
// person to import, connect, or go somewhere without giving them the way to do it.
const NAMES_AN_ACTION =
  /\b(import (a |some |your |a few months of )?(bank or card |card or loan )?statements?\b|connect a bank|link a bank|in Settings( ?,| ?&gt;| ?>| under)|on the (Retirement|Budgets?|Loans|Documents|What if|Transactions|Banks|Goals|Net worth) (screen|page)|on (Retirement|Loans|Documents)\b(?! (screen|page)))/i;

/** Places where naming the step without a link is right: explanations, not empty states,
 *  or the step is a button right beside the text. Keep this short. */
const ALLOWED: [file: string, text: string][] = [
  ["Banks.svelte", "No bank data is sent until you connect a bank"], // privacy explainer beside the Connect button
  ["BudgetGrid.svelte", "Your own categories take over once you import a statement"], // notice on a working grid
  ["AddPicker.svelte", "Settings, AI"], // inside the Add dialog, describing where the AI is chosen
  ["CloudConsent.svelte", "Settings, AI"], // consent dialog
  ["AiSetup.svelte", "Settings, AI"], // first-run setup
  ["PlanVsActual.svelte", "import statements or add your accounts"], // buttons right below
  ["NetWorth.svelte", "Import a statement or add an account"], // buttons right below
  ["AddPicker.svelte", "from a linked bank or an imported statement are added for you"], // Link a bank and Import buttons right below
  ["Documents.svelte", "Import statements automatically</h2>"], // the tip's heading
  ["Folders.svelte", "on the Documents page"], // a status line after filing, in Settings
  ["Documents.svelte", "You can set this up any time in Settings, Folders"], // tip with its own Set up button
];

function markupText(src: string): string[] {
  const body = src
    .replace(/<script[\s\S]*?<\/script>/g, "")
    .replace(/<style[\s\S]*?<\/style>/g, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<TbGoLink\b[\s\S]*?<\/TbGoLink>/g, "LINK")
    .replace(/<button\b[\s\S]*?<\/button>/g, "BUTTON")
    // ScreenBody hints are checked through their actions prop below.
    .replace(/<ScreenBody\b[^>]*>/g, "");
  return body.split("\n");
}

describe("every empty state's actions are clickable", () => {
  // Every screen's source, as text.
  const sources = import.meta.glob("./*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
  const files = Object.keys(sources).map((p) => p.slice(2));
  const read = (f: string) => sources[`./${f}`];

  it("finds the screens", () => expect(files.length).toBeGreaterThan(100));

  it("names no step as plain text", () => {
    const bad: string[] = [];
    for (const f of files) {
      markupText(read(f)).forEach((line) => {
        if (!NAMES_AN_ACTION.test(line)) return;
        if (ALLOWED.some(([af, t]) => af === f && line.includes(t))) return;
        bad.push(`${f}: ${line.trim().slice(0, 160)}`);
      });
    }
    expect(bad).toEqual([]);
  });

  it("gives every ScreenBody hint buttons for its steps", () => {
    const bare: string[] = [];
    for (const f of files) {
      for (const m of read(f).matchAll(/<ScreenBody\b[^>]*>/g)) {
        const hint = /hint="([^"]*)"/.exec(m[0])?.[1] ?? "";
        if (/import|connect|statement/i.test(hint) && !/actions=/.test(m[0])) bare.push(`${f}: ${hint}`);
      }
    }
    expect(bare).toEqual([]);
  });
});
