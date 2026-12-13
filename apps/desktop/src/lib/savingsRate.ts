/** Share of income kept (net ÷ income), as a whole percent; null when there was no income. */
export function savingsRate(incomeCents: number, netCents: number): number | null {
  if (incomeCents <= 0) return null;
  return Math.round((netCents / incomeCents) * 100);
}

/** Rate across several periods: total net over total income, so big months weigh more. */
export function overallSavingsRate(rows: { incomeCents: number; netCents: number }[]): number | null {
  const income = rows.reduce((s, r) => s + r.incomeCents, 0);
  const net = rows.reduce((s, r) => s + r.netCents, 0);
  return savingsRate(income, net);
}

/** "23%", "−8%" or "—". */
export function formatRate(rate: number | null): string {
  if (rate === null) return "—";
  return rate < 0 ? `−${Math.abs(rate)}%` : `${rate}%`;
}
