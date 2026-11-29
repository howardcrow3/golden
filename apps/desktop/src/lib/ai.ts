import type { AiFeature, AiSettings, Credits, FeatureEngine } from "./api";

/** The features with their own Local/Cloud switch, and what each sends when set to Cloud. */
export const FEATURES: { key: AiFeature; title: string; sends: string }[] = [
  { key: "assistant", title: "Ask and What if", sends: "Your question, and first names and retirement ages for What if" },
  { key: "categorize", title: "Categorize transactions", sends: "Merchant names and descriptions, with account numbers hidden" },
  { key: "explain", title: "Plan explanations and suggestions", sends: "A few rounded facts about the plan, such as the success rate and ages" },
];

/** The engine a feature is set to, "local" when it is missing. */
export function engineOf(s: AiSettings, f: AiFeature): "local" | "cloud" {
  return s.features.find((x) => x.feature === f)?.engine ?? "local";
}

/** The feature list with one switch changed. */
export function withEngine(s: AiSettings, f: AiFeature, engine: "local" | "cloud"): FeatureEngine[] {
  const rest = s.features.filter((x) => x.feature !== f);
  return [...rest, { feature: f, engine }];
}

/** "1 Dec" for a reset date, or "next month" when it is missing. */
export function resetDay(iso: string | null | undefined): string {
  if (!iso) return "next month";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "next month";
  return d.toLocaleDateString("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });
}

/** "312 of 1,000 used · resets 1 Dec". */
export function creditLine(c: Credits): string {
  const n = (x: number) => x.toLocaleString("en-US");
  const reset = c.resetsAt ? ` · resets ${resetDay(c.resetsAt)}` : "";
  return `${n(c.used)} of ${n(c.limit)} used${reset}`;
}

/** Meter width, 0 to 100. */
export function creditPercent(c: Credits): number {
  if (!c.limit) return 0;
  return Math.max(0, Math.min(100, Math.round((c.used / c.limit) * 100)));
}
