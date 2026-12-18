// One data entry pattern (turtlebox-ui docs/DATA-ENTRY.md, agreed with Howard 2026-12-17):
// lists add through a blank row, items open in the shared SideSheet, and everything saves as
// you edit. These sweeps fail when a screen brings back a Save button or a hand-made dialog.
import { describe, expect, it } from "vitest";

const sources = import.meta.glob("./*.svelte", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

/** The visible text of each <button>…</button>, tags and expressions kept as written. */
function buttons(src: string): string[] {
  return [...src.matchAll(/<button\b[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1].replace(/\s+/g, " ").trim());
}

describe("data entry guard", () => {
  it("has no Save buttons: forms autosave and files say Export", () => {
    const found: string[] = [];
    for (const [file, src] of Object.entries(sources)) {
      for (const text of buttons(src)) {
        // "Save up" is the kind of goal, not a save.
        if (/\bSave\b/.test(text.replace(/Save up/g, ""))) found.push(`${file}: ${text}`);
      }
    }
    expect(found, "Use autosave (autosave.svelte.ts) instead of a Save button; a file button says Export").toEqual([]);
  });

  // Dialogs that are not data entry forms: consent, pickers, the command palette, the camera.
  // A new form opens in SideSheet.svelte instead of a dialog of its own.
  const DIALOGS = new Set([
    "./AddPicker.svelte",
    "./AiSetup.svelte",
    "./CameraScan.svelte",
    "./CategoryDetails.svelte",
    "./CloudConsent.svelte",
    "./CommandPalette.svelte",
    "./CustomizeDashboard.svelte",
    "./Documents.svelte",
    "./DownloadsPanel.svelte",
    "./PayDown.svelte",
    // The payoff after a setup stage: no form in it.
    "./Reveal.svelte",
    "./Settings.svelte",
    "./SideSheet.svelte",
    "./TermsGate.svelte",
  ]);

  it("opens no new hand-made dialogs", () => {
    const found = Object.entries(sources)
      .filter(([file, src]) => /role="dialog"/.test(src) && !DIALOGS.has(file))
      .map(([file]) => file);
    expect(found, "Open item forms in SideSheet.svelte (docs/DATA-ENTRY.md)").toEqual([]);
  });
});
