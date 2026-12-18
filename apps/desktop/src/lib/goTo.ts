// Any screen can send the person somewhere: a screen, a Settings tab, or an Add picker.
// Empty states and hints use this so every action they name is a working link.
import { openAddPicker } from "./addPickerState.svelte";

export const NAVIGATE_EVENT = "golden:navigate";

/** Where a link can go: a screen name (see navTree PAGES), "Import" (the Documents
 *  screen), "Settings > Family" and the like, or "Add account" / "Add debt". */
export type GoTarget = string;

export function goTo(to: GoTarget): void {
  if (to === "Add account") return openAddPicker("asset");
  if (to === "Add debt") return openAddPicker("debt");
  window.dispatchEvent(new CustomEvent(NAVIGATE_EVENT, { detail: to }));
}

/** "Settings > Family" gives "Family"; anything else gives null. */
export function settingsTab(to: string): string | null {
  const m = /^Settings\s*>\s*(.+)$/.exec(to);
  return m ? m[1].trim() : null;
}
