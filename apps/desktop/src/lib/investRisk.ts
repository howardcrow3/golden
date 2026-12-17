import type { RiskProfile } from "./api";

const KEY = "golden.investments.risk";
const OK: RiskProfile[] = ["conservative", "moderate", "aggressive"];

/** The risk profile last used for the check-up on this computer (moderate until one is picked). */
export function loadRisk(): RiskProfile {
  try {
    const v = localStorage.getItem(KEY) as RiskProfile | null;
    return v && OK.includes(v) ? v : "moderate";
  } catch {
    return "moderate";
  }
}
export function saveRisk(r: RiskProfile): void {
  try {
    localStorage.setItem(KEY, r);
  } catch {
    /* ignore */
  }
}
