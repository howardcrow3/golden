// Small helpers the guided setup steps share.
import type { Recurring } from "../api";

const iso = (d: Date) => d.toISOString().slice(0, 10);
/** The last 12 months, up to today, as from/to days. */
export function lastYear(today = new Date()): [string, string] {
  const from = new Date(today);
  from.setFullYear(from.getFullYear() - 1);
  return [iso(from), iso(today)];
}
/** Where setup looks for things that recur: two years, so bills that come once or twice a year show. */
export function recurringWindow(today = new Date()): [string, string] {
  const from = new Date(today);
  from.setFullYear(from.getFullYear() - 2);
  return [iso(from), iso(today)];
}
const STEP_DAYS: Record<string, number> = { weekly: 7, "every two weeks": 14, biweekly: 14, "twice a month": 15, semimonthly: 15, monthly: 30, quarterly: 91, "twice a year": 182, yearly: 365 };
/**
 * Leave out what has stopped: an item whose last payment is more than two of its steps (and two
 * weeks) before the newest one Golden has seen. Measured from the newest line, not today, so
 * statements that end a while back still show everything.
 */
export function stillGoing<T extends Recurring>(r: T[]): T[] {
  const newest = r.reduce((a, x) => (x.lastSeen > a ? x.lastSeen : a), "");
  if (!newest) return r;
  const end = Date.parse(newest);
  return r.filter((x) => (end - Date.parse(x.lastSeen)) / 86_400_000 <= 2 * (STEP_DAYS[x.cadence.toLowerCase()] ?? 30) + 14);
}
/** Regular money in that is pay: into checking or savings, and not marked "not pay". */
export const payRows = (r: Recurring[]) => stillGoing(r).filter((x) => (x.pay === undefined ? x.typicalCents > 0 : x.pay)).sort((a, b) => b.yearlyCents - a.yearlyCents);
/** Bank text for money moved to another account of yours ("JPMORGAN CHASE EXT TRNSFR", "ONLINE TRANSFER"). */
export const looksLikeTransfer = (payee: string) => /\b(ext\.?\s*trnsfr|trnsfr|xfer|transfer|tfr)\b/i.test(payee);
/**
 * Whether pay can land in this account: checking, savings, or a taxable brokerage account (a
 * cash management account takes direct deposit like checking), never a 401(k), IRA or HSA.
 * Mirrors pay_lands_in in recurring.rs.
 */
export function payLandsIn(name: string, kind: string): boolean {
  const k = (kind ?? "").toLowerCase();
  if (["", "checking", "savings", "other"].includes(k)) return true;
  if (/retire|ira|401|403|457|hsa|roth|pension|529/.test(`${k} ${(name ?? "").toLowerCase()}`)) return false;
  return k === "investment" || k.includes("brokerage");
}
/** Brokerage money in that is investing, not income: trades, dividends, interest. */
export const looksLikeInvesting = (payee: string) =>
  /(dividend|reinvest|interest|you sold|cap gain|redemption|withdrawal|distribution|rollover|vanguard|fidelity|schwab|brokerage|edward jones|e\*trade|etrade)/i.test(payee) ||
  /\b(sold|sell|529|vgi|ira|401k|hsa)\b/i.test(payee);
/** Payroll words employers' deposits carry ("MICROSOFT EDIPAYMENT"). Mirrors looks_like_payroll in recurring.rs. */
export const looksLikePayroll = (payee: string) => /(payroll|edipayment|edi pymnt|edi payment|salary|direct dep|dir dep|paycheck|paychk|net pay|\badp\b|gusto|paychex)/i.test(payee);
/** Money in on a schedule, where pay lands, that the person said is not pay. */
export const notPayRows = (r: Recurring[]) => stillGoing(r).filter((x) => x.pay === false && x.typicalCents > 0 && payLandsIn(x.account ?? "", x.accountKind ?? ""));
/** Money out on a schedule that isn't a transfer: bills and subscriptions. */
export const billRows = (r: Recurring[]) => stillGoing(r).filter((x) => x.typicalCents < 0 && x.category !== "Transfer" && !looksLikeTransfer(x.payee)).sort((a, b) => a.yearlyCents - b.yearlyCents);
/** Money moved between your own accounts on a schedule: saving, investing, card payments. */
export const transferRows = (r: Recurring[]) => stillGoing(r).filter((x) => x.typicalCents < 0 && (x.category === "Transfer" || looksLikeTransfer(x.payee))).sort((a, b) => a.yearlyCents - b.yearlyCents);
/** A yearly total as a month. */
export const perMonth = (yearlyCents: number) => Math.round(Math.abs(yearlyCents) / 12);
/** "Monthly", "Every 2 weeks"... from the cadence the app reports. */
export function cadenceLabel(c: string): string {
  const k = c.toLowerCase();
  const map: Record<string, string> = { weekly: "Every week", biweekly: "Every 2 weeks", "every two weeks": "Every 2 weeks", "twice a year": "Twice a year", semimonthly: "Twice a month", "twice a month": "Twice a month", monthly: "Every month", quarterly: "Every 3 months", yearly: "Every year", annual: "Every year" };
  return map[k] ?? c.charAt(0).toUpperCase() + c.slice(1);
}

/** "ACME CORP PAYROLL" reads as "Acme Corp payroll"; names already in mixed case stay as they are. */
export function niceName(s: string): string {
  if (s !== s.toUpperCase() || !/[A-Z]/.test(s)) return s;
  const small = new Set(["payroll", "payment", "deposit", "transfer", "from", "to", "and", "of"]);
  return s
    .split(/\s+/)
    .map((W, i) => {
      // Short words and ones with & or digits are likely initials (PG&E, IRS, 401K): keep them.
      if (W.length <= 3 && !small.has(W.toLowerCase())) return W;
      if (/[&0-9]/.test(W)) return W;
      const w = W.toLowerCase();
      return i > 0 && small.has(w) ? w : w.charAt(0).toUpperCase() + w.slice(1);
    })
    .join(" ");
}

/** "The 1st", "The 22nd": the day of the month a monthly bill comes, from when it's next due. */
export function dayOfMonth(day: string): string {
  const d = Number(day.slice(8, 10));
  if (!d) return "";
  const suffix = d % 10 === 1 && d !== 11 ? "st" : d % 10 === 2 && d !== 12 ? "nd" : d % 10 === 3 && d !== 13 ? "rd" : "th";
  return `The ${d}${suffix}`;
}
/** When a bill comes: the day of the month for monthly ones, else how often. */
export const whenLabel = (r: Recurring) => (r.cadence.toLowerCase() === "monthly" ? dayOfMonth(r.nextExpected || r.lastSeen) || cadenceLabel(r.cadence) : cadenceLabel(r.cadence));

/** A transfer that pays off a card rather than saving. */
export const isCardPayment = (r: Recurring) => /\b(amex|american express|card|visa|mastercard|discover|capital one|citi|payment)\b/i.test(r.payee);

export interface SpendGroup {
  category: string;
  merchants: string;
  count: number;
  monthlyCents: number;
}
/** Spending lines grouped by category, biggest first, with the merchants that make each one up. */
export function spendGroups(lines: { payee: string; amountCents: number; category: string | null }[], months = 12): SpendGroup[] {
  const m = new Map<string, { count: number; cents: number; payees: Map<string, number> }>();
  for (const l of lines) {
    if (!l.category) continue;
    const g = m.get(l.category) ?? { count: 0, cents: 0, payees: new Map() };
    g.count += 1;
    g.cents += -l.amountCents;
    const p = niceName(l.payee);
    g.payees.set(p, (g.payees.get(p) ?? 0) - l.amountCents);
    m.set(l.category, g);
  }
  return [...m.entries()]
    .map(([category, g]) => {
      const names = [...g.payees.entries()].sort((a, b) => b[1] - a[1]).map(([n]) => n);
      const shown = names.slice(0, 3);
      const rest = names.length - shown.length;
      const merchants = rest > 0 ? `${shown.join(", ")} and ${rest} more` : shown.length > 1 ? `${shown.slice(0, -1).join(", ")} and ${shown[shown.length - 1]}` : (shown[0] ?? "");
      return { category, merchants, count: g.count, monthlyCents: Math.round(g.cents / months) };
    })
    .sort((a, b) => b.monthlyCents - a.monthlyCents);
}

/** Brands banks print in many ways, and the name to show. */
const BRANDS: [RegExp, string][] = [
  [/\bny\s*times\b|\bnytimes\b|new york times/i, "NY Times"],
  [/netflix/i, "Netflix"],
  [/spotify/i, "Spotify"],
  [/\bhulu\b/i, "Hulu"],
  [/disney\s*(plus|\+)/i, "Disney+"],
  [/\bmax\.com\b|\bhbo\s*max\b/i, "Max"],
  [/apple\.com\/bill|apple\s*com\s*bill|\bitunes\b/i, "Apple"],
  [/amazon\s*prime|amzn\s*prime|prime\s*video/i, "Amazon Prime"],
  [/youtube/i, "YouTube"],
  [/microsoft|\bmsft\b/i, "Microsoft"],
  [/\badobe\b/i, "Adobe"],
  [/dropbox/i, "Dropbox"],
  [/liberty\s*mutual/i, "Liberty Mutual"],
  [/\bgeico\b/i, "GEICO"],
  [/state\s*farm/i, "State Farm"],
  [/\bprogressive\b/i, "Progressive"],
  [/\ballstate\b/i, "Allstate"],
  [/key\s*bank/i, "KeyBank"],
  [/jpmorgan|\bchase\b/i, "Chase"],
  [/wells\s*fargo/i, "Wells Fargo"],
  [/bank\s*of\s*america|\bbofa\b/i, "Bank of America"],
  [/capital\s*one/i, "Capital One"],
  [/\bamex\b|american\s*express/i, "American Express"],
  [/comcast|xfinity/i, "Xfinity"],
  [/verizon/i, "Verizon"],
  [/t-?mobile/i, "T-Mobile"],
  [/\bat&t\b/i, "AT&T"],
  [/pg&e|pacific\s*gas/i, "PG&E"],
  [/puget\s*sound\s*energy/i, "Puget Sound Energy"],
];
/** What the payment is for, from words banks add after the name. */
function kindOf(raw: string): string {
  if (looksLikeTransfer(raw)) return "transfer";
  if (/\bmortgage\b|\bmtg\b/i.test(raw)) return "mortgage";
  if (/\bloan\b/i.test(raw)) return "loan";
  if (/\binsurance\b|\bins\b|\bprem(ium)?\b/i.test(raw)) return "insurance";
  return "";
}
/** Words banks put around the merchant's name. */
const NOISE = /^(debit|credit|ach|pos|purchase|recurring|preauthorized|pre-authorized|online|electronic|withdrawal|payment|pmt|web|ppd|ccd|paypal|sq|tst|checkcard|card|visa)$/i;

/**
 * A merchant name from the bank's text: "PAYPAL *NY TIMES NYTIM 402-935-7733 NY AUTHID:0929" is
 * "NY Times", "DEBIT KEYBANK NA LOAN PMT" is "KeyBank loan". The raw text stays in the lines behind it.
 */
export function merchantName(raw: string): string {
  const kind = kindOf(raw);
  const brand = BRANDS.find(([re]) => re.test(raw))?.[1];
  if (brand) return kind && !brand.toLowerCase().includes(kind) ? `${brand} ${kind}` : brand;
  const words: string[] = [];
  for (const w0 of raw.split(/[\s*]+/)) {
    const w = w0.replace(/^[^A-Za-z0-9&]+|[^A-Za-z0-9&.']+$/g, "");
    if (!w) continue;
    // A phone number, reference or id ends the name: nothing useful follows it.
    if (/\d/.test(w) && words.length > 0) break;
    if (/:/.test(w0) || /^#/.test(w0)) break;
    if (words.length === 0 && NOISE.test(w)) continue;
    if (/\d/.test(w)) continue;
    words.push(w);
  }
  // A trailing two-letter state ("... SEATTLE WA").
  if (words.length > 1 && /^[A-Z]{2}$/.test(words[words.length - 1])) words.pop();
  const name = words.join(" ").trim();
  return niceName(name || raw);
}

const SUBSCRIPTIONS = /netflix|spotify|hulu|disney|youtube|ny\s*times|nytimes|apple\.com|itunes|prime|max\.com|hbo|adobe|dropbox|microsoft|patreon|substack|audible|peacock|paramount/i;
/** Golden's guess at a bill's category from its text, for one the books haven't sorted yet. */
export function guessCategory(raw: string): string {
  const k = kindOf(raw);
  if (k === "mortgage") return "Mortgage";
  // Banks that mostly service home loans: their "loan pmt" is a mortgage (Howard's KeyBank one is).
  if (k === "loan" && /keybank|key bank|wells fargo home|chase home|rocket|quicken|us bank home|flagstar|guild mortgage/i.test(raw)) return "Mortgage";
  if (k === "loan") return "Loan payment";
  if (k === "insurance") return "Insurance";
  if (SUBSCRIPTIONS.test(raw)) return "Subscriptions";
  if (/energy|electric|\bgas\b|water|sewer|pg&e|utilit/i.test(raw)) return "Utilities";
  if (/verizon|t-?mobile|at&t|comcast|xfinity|spectrum|internet|wireless/i.test(raw)) return "Phone and internet";
  return "";
}

/** A mortgage payment: filed under Mortgage, or paid to a mortgage servicer. These belong to the home step. */
export const isMortgage = (r: { payee: string; category?: string | null }) =>
  r.category === "Mortgage" || /mortgage|\bmtg\b|carrington|mr\.?\s*cooper|nationstar|pennymac|newrez|shellpoint|loancare|cenlar|lakeview loan/i.test(r.payee);

export interface MerchantGroup {
  merchant: string;
  ids: number[];
  count: number;
  /** The category most of its lines have, or "" when none has one. */
  category: string;
  /** How many of its lines have no category. */
  unsorted: number;
  monthlyCents: number;
}
/** Spending lines grouped by the cleaned merchant name, biggest first. */
export function merchantGroups(lines: { id: number; payee: string; amountCents: number; category: string | null }[], months = 12): MerchantGroup[] {
  const m = new Map<string, { ids: number[]; cents: number; cats: Map<string, number>; unsorted: number }>();
  for (const l of lines) {
    const k = merchantName(l.payee);
    const g = m.get(k) ?? { ids: [] as number[], cents: 0, cats: new Map<string, number>(), unsorted: 0 };
    g.ids.push(l.id);
    g.cents += -l.amountCents;
    if (l.category) g.cats.set(l.category, (g.cats.get(l.category) ?? 0) + 1);
    else g.unsorted += 1;
    m.set(k, g);
  }
  return [...m.entries()]
    .map(([merchant, g]) => ({
      merchant,
      ids: g.ids,
      count: g.ids.length,
      category: [...g.cats.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "",
      unsorted: g.unsorted,
      monthlyCents: Math.round(g.cents / months),
    }))
    .sort((a, b) => b.monthlyCents - a.monthlyCents);
}
