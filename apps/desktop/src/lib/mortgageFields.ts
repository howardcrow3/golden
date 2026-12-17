// Text fields of the mortgage form and how they turn into MortgageDetails and back. Kept apart
// from MortgageForm.svelte so the parsing can be unit tested (not mortgageForm.ts, which clashes
// by case with MortgageForm.svelte on Mac and Windows).
import { emptyMortgage, type MortgageDetails } from "./api";
import { parseDollars } from "./money";

export interface MortgageFields {
  name: string;
  original: string;
  /** YYYY-MM, as an <input type="month"> gives it. */
  firstPayment: string;
  /** Years, or "other" to type months. */
  termYears: string;
  termMonths: string;
  rate: string;
  owed: string;
  payment: string;
  monthsLeft: string;
  /** Yearly property tax and insurance; stored monthly. */
  taxYear: string;
  insuranceYear: string;
  escrowed: boolean;
  /** Account id of a linked home as text, "new" for a new one, or "" for none. */
  home: string;
  homeValue: string;
  // Advanced
  pmi: string;
  pmiUntil: string;
  homePrice: string;
  adjustable: boolean;
  fixedYears: string;
  adjustEvery: string;
  expectedRate: string;
  firstCap: string;
  periodicCap: string;
  lifetimeCap: string;
  extra: string;
  skipDeduction: boolean;
}

export const TERM_CHOICES = ["30", "20", "15", "10", "other"] as const;

export function blankFields(): MortgageFields {
  return {
    name: "",
    original: "",
    firstPayment: "",
    termYears: "30",
    termMonths: "",
    rate: "",
    owed: "",
    payment: "",
    monthsLeft: "",
    taxYear: "",
    insuranceYear: "",
    escrowed: true,
    home: "",
    homeValue: "",
    pmi: "",
    pmiUntil: "",
    homePrice: "",
    adjustable: false,
    fixedYears: "5",
    adjustEvery: "12",
    expectedRate: "",
    firstCap: "2",
    periodicCap: "1",
    lifetimeCap: "",
    extra: "",
    skipDeduction: false,
  };
}

const dollars = (c: number | null | undefined) => (c == null ? "" : (c / 100).toFixed(c % 100 ? 2 : 0));
const percent = (bp: number | null | undefined) => (bp == null ? "" : String(bp / 100));

/** The form's text from saved details and what is owed now. */
export function fieldsFrom(d: MortgageDetails, owedCents: number | null, name = ""): MortgageFields {
  const f = blankFields();
  f.name = name;
  f.original = dollars(d.originalCents);
  f.firstPayment = d.firstPayment ?? "";
  if (d.termMonths == null) f.termYears = "30";
  else if (d.termMonths % 12 === 0 && ["30", "20", "15", "10"].includes(String(d.termMonths / 12))) f.termYears = String(d.termMonths / 12);
  else {
    f.termYears = "other";
    f.termMonths = String(d.termMonths);
  }
  f.rate = percent(d.aprBp);
  f.owed = dollars(owedCents);
  f.payment = dollars(d.paymentCents);
  f.monthsLeft = d.monthsLeft == null ? "" : String(d.monthsLeft);
  f.taxYear = d.propertyTaxCents ? dollars(d.propertyTaxCents * 12) : "";
  f.insuranceYear = d.insuranceCents ? dollars(d.insuranceCents * 12) : "";
  f.escrowed = d.escrowed;
  f.home = d.homeAccountId == null ? "" : String(d.homeAccountId);
  f.pmi = d.pmiCents ? dollars(d.pmiCents) : "";
  f.pmiUntil = d.pmiUntil ?? "";
  f.homePrice = dollars(d.homePriceCents);
  if (d.arm) {
    f.adjustable = true;
    f.fixedYears = String(d.arm.fixedMonths / 12);
    f.adjustEvery = String(d.arm.adjustEveryMonths);
    f.expectedRate = percent(d.arm.expectedBp);
    f.firstCap = percent(d.arm.firstCapBp);
    f.periodicCap = percent(d.arm.periodicCapBp);
    f.lifetimeCap = d.arm.lifetimeCapBp ? percent(d.arm.lifetimeCapBp) : "";
  }
  f.extra = d.extraCents ? dollars(d.extraCents) : "";
  f.skipDeduction = d.skipDeduction;
  return f;
}

export interface Parsed {
  details: MortgageDetails;
  owedCents: number | null;
  newHomeCents: number | null;
  /** Field key and a plain message, for the first few problems. */
  errors: { field: keyof MortgageFields; message: string }[];
}

/** The form's text as details; blank fields stay blank, bad ones are listed in `errors`. */
export function parseFields(f: MortgageFields): Parsed {
  const errors: Parsed["errors"] = [];
  const money = (field: keyof MortgageFields, what: string): number | null => {
    const t = String(f[field]).trim();
    if (!t) return null;
    const c = parseDollars(t);
    if (c === null || c < 0) {
      errors.push({ field, message: `Enter ${what} as a dollar amount.` });
      return null;
    }
    return c;
  };
  const rate = (field: keyof MortgageFields, what: string): number | null => {
    const t = String(f[field]).trim().replace(/%$/, "").trim();
    if (!t) return null;
    const n = Number(t);
    if (!Number.isFinite(n) || n < 0 || n > 100) {
      errors.push({ field, message: `Enter ${what} as a percent, from 0 to 100.` });
      return null;
    }
    return Math.round(n * 100);
  };
  const whole = (field: keyof MortgageFields, what: string, max: number): number | null => {
    const t = String(f[field]).trim();
    if (!t) return null;
    const n = Number(t);
    if (!Number.isInteger(n) || n < 1 || n > max) {
      errors.push({ field, message: `Enter ${what} as a whole number from 1 to ${max}.` });
      return null;
    }
    return n;
  };
  const month = (field: keyof MortgageFields, what: string): string | null => {
    const t = String(f[field]).trim();
    if (!t) return null;
    if (!/^\d{4}-\d{2}$/.test(t) || Number(t.slice(5)) < 1 || Number(t.slice(5)) > 12) {
      errors.push({ field, message: `Pick the month and year of ${what}.` });
      return null;
    }
    return t;
  };

  const d = emptyMortgage();
  d.originalCents = money("original", "the amount borrowed");
  d.firstPayment = month("firstPayment", "the first payment");
  d.termMonths = f.termYears === "other" ? whole("termMonths", "the term in months", 600) : Number(f.termYears) * 12;
  d.aprBp = rate("rate", "the interest rate");
  const owedCents = money("owed", "what you owe now");
  d.paymentCents = money("payment", "the principal and interest");
  d.monthsLeft = whole("monthsLeft", "months left", 600);
  const tax = money("taxYear", "the yearly property tax");
  const ins = money("insuranceYear", "the yearly insurance");
  d.propertyTaxCents = tax ? Math.round(tax / 12) : 0;
  d.insuranceCents = ins ? Math.round(ins / 12) : 0;
  d.escrowed = f.escrowed;
  let newHomeCents: number | null = null;
  if (f.home === "new") newHomeCents = money("homeValue", "the home's value now");
  else if (f.home) d.homeAccountId = Number(f.home);
  d.pmiCents = money("pmi", "PMI") ?? 0;
  d.pmiUntil = month("pmiUntil", "the last PMI payment");
  d.homePriceCents = money("homePrice", "the price you paid");
  if (f.adjustable) {
    const fixed = Number(f.fixedYears);
    if (!Number.isFinite(fixed) || fixed < 0 || fixed > 30) errors.push({ field: "fixedYears", message: "Enter the fixed years, like 5, 7 or 10." });
    const every = whole("adjustEvery", "months between resets", 120);
    d.arm = {
      fixedMonths: Math.round((Number.isFinite(fixed) ? fixed : 0) * 12),
      adjustEveryMonths: every ?? 12,
      expectedBp: rate("expectedRate", "the rate you expect after it resets") ?? d.aprBp ?? 0,
      firstCapBp: rate("firstCap", "the first-change cap") ?? 0,
      periodicCapBp: rate("periodicCap", "the cap on later changes") ?? 0,
      lifetimeCapBp: rate("lifetimeCap", "the highest rate allowed") ?? 0,
    };
  }
  d.extraCents = money("extra", "the extra payment") ?? 0;
  d.skipDeduction = f.skipDeduction;
  return { details: d, owedCents, newHomeCents, errors };
}

/** "Dec 2051" for "2051-12". */
export function monthName(ym: string | null | undefined): string {
  if (!ym || !/^\d{4}-\d{2}$/.test(ym)) return "";
  const d = new Date(Number(ym.slice(0, 4)), Number(ym.slice(5)) - 1, 1);
  return d.toLocaleDateString(undefined, { month: "short", year: "numeric" });
}
