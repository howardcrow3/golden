// Yearly contribution limits (IRS IR-2025-111 and Rev. Proc. 2025-19).
// Amounts are in cents.

export const LIMITS_YEAR = 2026;

export const LIMITS = {
  deferral: 2_450_000,
  catchUp50: 800_000,
  catchUp60to63: 1_125_000,
  ira: 750_000,
  iraCatchUp50: 110_000,
  hsaSelf: 440_000,
  hsaFamily: 875_000,
  hsaCatchUp55: 100_000,
};

/** Age reached by 31 December of `year`, or null without a valid birth date. */
export function ageAtYearEnd(birthDate: string, year: number = LIMITS_YEAR): number | null {
  const m = /^(\d{4})-\d{2}-\d{2}$/.exec(birthDate ?? "");
  if (!m) return null;
  const age = year - Number(m[1]);
  return age >= 0 && age < 130 ? age : null;
}

export interface Limits {
  deferral: number;
  ira: number;
  hsaSelf: number;
  hsaFamily: number;
}

export function limitsFor(age: number | null): Limits {
  const a = age ?? 0;
  let deferral = LIMITS.deferral;
  if (a >= 60 && a <= 63) deferral += LIMITS.catchUp60to63;
  else if (a >= 50) deferral += LIMITS.catchUp50;
  const ira = LIMITS.ira + (a >= 50 ? LIMITS.iraCatchUp50 : 0);
  const hsaExtra = a >= 55 ? LIMITS.hsaCatchUp55 : 0;
  return {
    deferral,
    ira,
    hsaSelf: LIMITS.hsaSelf + hsaExtra,
    hsaFamily: LIMITS.hsaFamily + hsaExtra,
  };
}

function dollars(cents: number): string {
  return "$" + Math.round(cents / 100).toLocaleString("en-US");
}

/** A short hint about the year's limits for one paycheck's saving. */
export function limitHint(
  age: number | null,
  saving: number | null,
  hsa: number | null,
): { text: string; over: boolean } {
  const l = limitsFor(age);
  const parts = [
    `${LIMITS_YEAR} limits: 401(k) ${dollars(l.deferral)}`,
    `IRA ${dollars(l.ira)}`,
    `HSA ${dollars(l.hsaSelf)} self or ${dollars(l.hsaFamily)} family`,
  ];
  let text = parts.join(", ") + ".";
  let over = false;
  if (saving !== null && saving > l.deferral) {
    over = true;
    text += ` 401(k) saving of ${dollars(saving)} a year is more than the limit.`;
  }
  if (hsa !== null && hsa > l.hsaFamily) {
    over = true;
    text += ` HSA ${dollars(hsa)} is more than the family limit.`;
  }
  return { text, over };
}

/**
 * Employer match from a formula: `rate`% of what you save, on savings up to `upTo`% of pay
 * (the usual "50% of the first 6%"). Cents a year; never more than the yearly limit allows.
 */
export function matchFromFormula(payCents: number, savingCents: number, ratePct: number, upToPct: number): number {
  if (payCents <= 0 || savingCents <= 0 || ratePct <= 0 || upToPct <= 0) return 0;
  const matched = Math.min(savingCents, Math.round((payCents * upToPct) / 100));
  return Math.round((matched * ratePct) / 100);
}
