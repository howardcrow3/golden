// One "how you invest" choice that sets both market assumptions together, instead of
// picking a return and a swing size separately.

export type RiskLevel = "gentle" | "balanced" | "aggressive";

export const RISK_LEVELS: { level: RiskLevel; label: string; ret: string; swing: string }[] = [
  { level: "gentle", label: "Mostly bonds (about 30% stocks)", ret: "Cautious", swing: "Gentle" },
  { level: "balanced", label: "Balanced (about 60% stocks)", ret: "Historical", swing: "Balanced" },
  { level: "aggressive", label: "Mostly stocks (about 90% stocks)", ret: "Optimistic", swing: "Aggressive" },
];

/** The level the current picks match, or "custom" when they were chosen separately. */
export function riskOf(picks: Record<string, string>): RiskLevel | "custom" {
  const ret = picks.real_return ?? "Historical";
  const swing = picks.return_volatility ?? "Balanced";
  return RISK_LEVELS.find((r) => r.ret === ret && r.swing === swing)?.level ?? "custom";
}

/** Picks with both market assumptions set for `level`; other picks are kept. */
export function withRisk(picks: Record<string, string>, level: RiskLevel): Record<string, string> {
  const r = RISK_LEVELS.find((x) => x.level === level);
  if (!r) return picks;
  return { ...picks, real_return: r.ret, return_volatility: r.swing };
}
