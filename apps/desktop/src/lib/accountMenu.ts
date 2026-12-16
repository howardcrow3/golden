import type { LicenseStatus } from "./api";
import { pillText, type PillTone } from "./licenseText";

export type Theme = "system" | "light" | "dark";

/** The three theme buttons: icon-only, so each needs a name for screen readers and tooltips. */
export const themeChoices: { value: Theme; label: string }[] = [
  { value: "system", label: "Match system" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** Settings rows in the account menu. Feedback is left out: it has its own "Send feedback" row at the bottom. */
export function menuRows<T extends string>(tabs: readonly T[]): T[] {
  return tabs.filter((t) => t !== "Feedback");
}

/**
 * The one header row at the top of the account menu (turtlebox-ui account menu, simplified in CeeVee 2026-12-15).
 * Golden has no sign-in, so the row names the app; the tag is the licence status and opens Settings > Licence.
 * `buy` is shown while the trial is nearly over or has ended.
 */
export function accountHeader(l: LicenseStatus | null): { initial: string; name: string; tag: { text: string; tone: PillTone } | null; buy: boolean } {
  const tag = pillText(l);
  const buy = !!l && l.state !== "licensed" && !!tag && tag.tone !== "ok";
  return { initial: "G", name: "Golden", tag, buy };
}
