// Tiles and helpers for the Add an account or asset and Add a debt pickers. Kept apart from the
// Svelte files so the choices and the math can be unit tested.

export type PickerKind = "asset" | "debt";

/** What a tile does when picked: open a form in the picker, or go to another screen. */
export type TileAction =
  | { form: "balance" | "ticker" | "estimate" }
  | { form: "value"; kind: string }
  | { form: "debt"; kind: string }
  | { form: "mortgage" }
  | { go: "Banks" | "Documents" }
  | { form: "connected" };

export interface Tile {
  id: string;
  title: string;
  blurb: string;
  /** Name of its drawing in AddArt. */
  art: string;
  /** "wide" tiles span two columns. */
  size?: "wide";
  /** Short tag: whether anything goes online. */
  tag?: string;
  action: TileAction;
}

export const ASSET_TILES: Tile[] = [
  { id: "bank", title: "Banks and brokerages", blurb: "Link an account so balances and transactions come in by themselves.", art: "bank", size: "wide", tag: "Goes online, opt-in", action: { go: "Banks" } },
  { id: "statements", title: "Statements and scans", blurb: "Drop in a PDF or CSV, or scan paper. Read on this computer.", art: "statement", tag: "Offline", action: { go: "Documents" } },
  { id: "ticker", title: "Stocks and funds", blurb: "Track shares by ticker with a price you type.", art: "ticker", tag: "Offline", action: { form: "ticker" } },
  { id: "balance", title: "Account balance", blurb: "Savings, checking, a 401(k) or HSA with no statements here.", art: "balance", tag: "Offline", action: { form: "balance" } },
  { id: "home", title: "Real estate", blurb: "Your home, a rental or land.", art: "home", action: { form: "value", kind: "Property" } },
  { id: "vehicle", title: "Vehicles", blurb: "Cars, trucks, boats, RVs.", art: "vehicle", action: { form: "value", kind: "Vehicle" } },
  { id: "valuables", title: "Metals and collectibles", blurb: "Gold, silver, art, watches, cards.", art: "valuables", action: { form: "value", kind: "Precious metals" } },
  { id: "estimate", title: "AI estimate", blurb: "No price to look up? Describe it and get a rough range.", art: "estimate", size: "wide", tag: "Estimate", action: { form: "estimate" } },
  { id: "other", title: "Something else", blurb: "Private company shares, a loan you made, anything with a value.", art: "other", size: "wide", action: { form: "value", kind: "Other asset" } },
];

export const DEBT_TILES: Tile[] = [
  { id: "mortgage", title: "Mortgage", blurb: "Home loan: payment, escrow, the home it's on. Fill it from a statement.", art: "mortgage", size: "wide", action: { form: "mortgage" } },
  { id: "card", title: "Credit card", blurb: "A balance you carry month to month.", art: "card", action: { form: "debt", kind: "Credit card" } },
  { id: "auto", title: "Auto loan", blurb: "Car, truck or boat financing.", art: "vehicle", action: { form: "debt", kind: "Auto loan" } },
  { id: "student", title: "Student loan", blurb: "Federal or private.", art: "student", action: { form: "debt", kind: "Student loan" } },
  { id: "personal", title: "Personal loan", blurb: "From a bank, credit union or app.", art: "personal", action: { form: "debt", kind: "Personal loan" } },
  { id: "heloc", title: "HELOC", blurb: "Home equity line or loan.", art: "heloc", action: { form: "debt", kind: "HELOC" } },
  { id: "medical", title: "Medical debt", blurb: "Hospital or doctor bills on a plan.", art: "medical", action: { form: "debt", kind: "Medical debt" } },
  { id: "family", title: "Family or friends", blurb: "Money a relative or friend lent you.", art: "family", action: { form: "debt", kind: "Family loan" } },
  { id: "connected", title: "Connected or imported", blurb: "Cards and loans from a linked bank or a statement.", art: "statement", size: "wide", action: { form: "connected" } },
  { id: "otherdebt", title: "Something else", blurb: "Taxes owed, buy now pay later, anything you owe.", art: "other", action: { form: "debt", kind: "Other debt" } },
];

/** The monthly payment that clears `owedCents` in `months` at `aprBp`, rounded up to a cent. */
export function amortizedPayment(owedCents: number, aprBp: number, months: number): number | null {
  if (!(owedCents > 0) || !(months > 0) || !(aprBp >= 0)) return null;
  const r = aprBp / 10000 / 12;
  const pay = r === 0 ? owedCents / months : (owedCents * r) / (1 - Math.pow(1 + r, -months));
  return Math.ceil(pay - 1e-9);
}

/** How many months a payment takes to clear a debt, or null when it never does. */
export function monthsToClear(owedCents: number, aprBp: number, paymentCents: number): number | null {
  if (!(owedCents > 0) || !(paymentCents > 0)) return null;
  const r = aprBp / 10000 / 12;
  if (r === 0) return Math.ceil(owedCents / paymentCents);
  if (paymentCents <= owedCents * r) return null;
  return Math.ceil(-Math.log(1 - (owedCents * r) / paymentCents) / Math.log(1 + r));
}

/** "6.5" or "6.5%" to basis points (650); null when it isn't a rate from 0 to 100. */
export function parseRate(input: string): number | null {
  const t = input.trim().replace(/%$/, "").trim();
  if (t === "") return 0;
  if (!/^\d+(\.\d+)?$/.test(t)) return null;
  const bp = Math.round(parseFloat(t) * 100);
  return bp >= 0 && bp <= 10000 ? bp : null;
}

/** Shares typed as "12", "12.5" or "1,200"; null when not a positive number. */
export function parseShares(input: string): number | null {
  const t = input.trim().replace(/,/g, "");
  if (!/^\d*(\.\d+)?$/.test(t) || t === "" || t === ".") return null;
  const n = parseFloat(t);
  return n > 0 ? n : null;
}

/** A ticker symbol, upper case, or null: 1 to 10 letters, digits, dots or dashes. */
export function cleanTicker(input: string): string | null {
  const t = input.trim().toUpperCase();
  return /^[A-Z0-9][A-Z0-9.\-]{0,9}$/.test(t) ? t : null;
}

/** "25 years 4 months" style text for a number of months. */
export function monthsText(m: number): string {
  const y = Math.floor(m / 12);
  const r = m % 12;
  const part = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
  if (!y) return part(r, "month");
  return r ? `${part(y, "year")} ${part(r, "month")}` : part(y, "year");
}
