// An account to show on Transactions when it next opens ("See its lines" on All accounts).
// Taken once, so the sidebar's Transactions opens unfiltered afterwards.
let pending = "";

export function showAccountLines(account: string): void {
  pending = account;
}

export function takeAccountFilter(): string {
  const a = pending;
  pending = "";
  return a ? `a:${a}` : "";
}
