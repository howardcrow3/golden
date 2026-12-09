// A rental property's yearly numbers: net operating income, cap rate, cash flow after the
// mortgage and the return on the cash put in. Amounts in cents, rates in percent.

export interface RentalInput {
  priceCents: number;
  downPct: number;
  ratePct: number;
  years: number;
  rentMonthlyCents: number;
  vacancyPct: number;
  /** Property tax, insurance and HOA, per year. */
  fixedYearlyCents: number;
  /** Repairs and upkeep as a share of rent. */
  maintenancePct: number;
  /** Property management as a share of rent. */
  managementPct: number;
}

export interface RentalResult {
  grossRentCents: number;
  operatingCostsCents: number;
  noiCents: number;
  capRate: number;
  mortgageYearlyCents: number;
  cashFlowCents: number;
  cashInCents: number;
  cashOnCash: number;
}

export function monthlyPayment(loanCents: number, ratePct: number, years: number): number {
  const n = Math.round(years * 12);
  if (loanCents <= 0 || n <= 0) return 0;
  const r = ratePct / 100 / 12;
  if (r === 0) return Math.round(loanCents / n);
  return Math.round((loanCents * r) / (1 - Math.pow(1 + r, -n)));
}

export function rental(i: RentalInput): RentalResult {
  const gross = Math.round(i.rentMonthlyCents * 12 * (1 - i.vacancyPct / 100));
  const variable = Math.round(i.rentMonthlyCents * 12 * ((i.maintenancePct + i.managementPct) / 100));
  const costs = i.fixedYearlyCents + variable;
  const noi = gross - costs;
  const loan = Math.round(i.priceCents * (1 - i.downPct / 100));
  const mortgage = monthlyPayment(loan, i.ratePct, i.years) * 12;
  const cashIn = i.priceCents - loan;
  const flow = noi - mortgage;
  return {
    grossRentCents: gross,
    operatingCostsCents: costs,
    noiCents: noi,
    capRate: i.priceCents > 0 ? noi / i.priceCents : 0,
    mortgageYearlyCents: mortgage,
    cashFlowCents: flow,
    cashInCents: cashIn,
    cashOnCash: cashIn > 0 ? flow / cashIn : 0,
  };
}
