import type { ChangeRow, EventRow, GlideRow, Household, PersonRow, ReplacementRow, StreamRow, StudentLoanRow, SurvivorRow, TaxLawRow } from "./api";
import { formatCents, parseDollars } from "./money";

/** Editable text version of a household: money and years are strings while being typed. */
export interface Form {
  /** `id` is the stable id the engine gave the person; empty for someone not saved yet. */
  people: { id: string; name: string; birthDate: string; retireAge: number; ss: string; relationship?: string }[];
  /** `id` is the stable id the engine gave the item, so alternate plans can name it. */
  streams: { id?: string; label: string; person: number; amount: string; start: string; end: string; contribution: string; selfEmployed: boolean; kind: string; match: string; hsa: string; growthBp?: number; limitCents?: number; changes?: ChangeRow[] }[];
  filing: Household["filing"];
  state: string;
  spending: string;
  cash: string;
  taxable: string;
  traditional: string;
  roth: string;
  picks: Record<string, string>;
  /** Not edited here, but kept so saving the form does not drop what the what-if chat added. */
  events: EventRow[];
  /** Recurring purchases, edited as rows by the Replacements card. */
  replacements: ReplacementRow[];
  /** Surviving partner settings, edited on their own screen; kept so saving here keeps them. */
  survivor?: SurvivorRow | null;
  spendingRule: string;
  withdrawalOrder: string;
  medicare: boolean;
  health: boolean;
  giving: string;
  /** Yearly needs: the floor guardrails and the 4% rule never cut below. Empty for none. */
  needs: string;
  /** The home, when it is part of the plan. */
  home: HomeForm | null;
  children: ChildForm[];
  locality: string;
  /** A planned move: the year and the two-letter state; both empty for none. */
  moveYear: string;
  moveState: string;
  /** The first person's age before which each account is left alone; empty for any time. */
  holdTaxable?: string;
  holdTraditional?: string;
  holdRoth?: string;
  healthDetail: HealthForm;
  /** The first person's share of the pre-tax balance as a percentage; empty to split by pay. */
  traditionalFirst: string;
  /** Estate report settings, edited on that screen and carried through untouched. */
  estate?: Household["estate"];
  /** Change over time for everyday spending (edited by ChangeOverTime, kept as stored). */
  spendingGrowthBp?: number;
  spendingLimitCents?: number;
  spendingChanges?: ChangeRow[];
  /** Student loans, edited on their own card (StudentLoans) and kept as stored. */
  studentLoans?: StudentLoanRow[];
  /** Glide path and tax-law what-if (edited by their own cards, kept as stored). */
  glide?: GlideRow;
  taxLaw?: TaxLawRow;
}

/** Healthcare figures as typed: dollars, whole years, and percentages. */
export interface HealthForm {
  pre65: string;
  post65: string;
  excessInflation: string;
  ltcStartAge: string;
  ltcYears: string;
  ltcAnnual: string;
  ltcChance: string;
}

export const DEFAULT_HEALTH: HealthForm = { pre65: "9,600", post65: "5,500", excessInflation: "1.5", ltcStartAge: "82", ltcYears: "3", ltcAnnual: "110,000", ltcChance: "50" };

export interface ChildForm {
  id?: string;
  name: string;
  birthYear: string;
  childcare: string;
  college: string;
  /** YYYY-MM-DD, or empty when only the year is known. */
  birthDate?: string;
  /** "child", "grandchild" or "dependent"; empty means child. */
  relationship?: string;
  /** Empty for the defaults (18, and 4 years). */
  collegeAge?: string;
  collegeYears?: string;
}

export function newChild(thisYear: number): ChildForm {
  return { name: "", birthYear: String(thisYear), childcare: "0", college: "0", birthDate: "", relationship: "", collegeAge: "", collegeYears: "" };
}

export interface HomeForm {
  value: string;
  basis: string;
  balance: string;
  /** Percent, such as 4.5. */
  rate: string;
  yearsLeft: string;
  sellYear: string;
  /** Percent of the price. */
  sellingCost: string;
  replacement: string;
  rentAfter: string;
}

export function newHome(): HomeForm {
  return { value: "0", basis: "0", balance: "0", rate: "4.5", yearsLeft: "25", sellYear: "", sellingCost: "6", replacement: "0", rentAfter: "0" };
}

const bp = (text: string, label: string): number => {
  const n = Number(text.trim());
  if (!Number.isFinite(n) || n < 0 || n > 30) throw new Error(`${label}: enter a percentage from 0 to 30.`);
  return Math.round(n * 100);
};

const pct = (text: string, label: string, max: number): number => {
  const n = Number(text.trim());
  if (!Number.isFinite(n) || n < 0 || n > max) throw new Error(`${label}: enter a percentage from 0 to ${max}.`);
  return Math.round(n * 100);
};

const dollars = (c: number) => formatCents(c, { whole: true }).replace("$", "");

export function toForm(h: Household): Form {
  return {
    people: h.people.map((p) => ({ id: p.id ?? "", name: p.name, birthDate: p.birthDate, retireAge: p.retireAge, ss: dollars(p.ssAnnualCents), relationship: p.relationship ?? "" })),
    streams: h.streams.map((s) => ({
      ...(s.id ? { id: s.id } : {}),
      label: s.label,
      person: s.person,
      amount: dollars(s.annualCents),
      start: s.startYear?.toString() ?? "",
      end: s.endYear?.toString() ?? "",
      contribution: dollars(s.contributionCents),
      selfEmployed: s.selfEmployed ?? false,
      kind: s.kind ?? "",
      match: dollars(s.employerMatchCents ?? 0),
      hsa: dollars(s.hsaCents ?? 0),
      ...(s.growthBp != null ? { growthBp: s.growthBp } : {}),
      ...(s.limitCents != null ? { limitCents: s.limitCents } : {}),
      ...(s.changes?.length ? { changes: s.changes } : {}),
    })),
    filing: h.filing,
    state: h.state,
    spending: dollars(h.spendingCents),
    cash: dollars(h.cashCents),
    taxable: dollars(h.taxableCents),
    traditional: dollars(h.traditionalCents),
    roth: dollars(h.rothCents),
    picks: h.picks,
    events: h.events ?? [],
    replacements: h.replacements ?? [],
    survivor: h.survivor ?? null,
    spendingRule: h.spendingRule ?? "fixed",
    withdrawalOrder: h.withdrawalOrder ?? "standard",
    medicare: h.medicare ?? true,
    health: h.health ?? false,
    giving: dollars(h.givingCents ?? 0),
    needs: h.needsCents == null ? "" : dollars(h.needsCents),
    home: h.home
      ? {
          value: dollars(h.home.valueCents),
          basis: dollars(h.home.basisCents),
          balance: dollars(h.home.mortgageBalanceCents),
          rate: String(h.home.mortgageRateBp / 100),
          yearsLeft: String(h.home.mortgageYearsLeft),
          sellYear: h.home.sellYear?.toString() ?? "",
          sellingCost: String(h.home.sellingCostBp / 100),
          replacement: dollars(h.home.replacementCostCents),
          rentAfter: dollars(h.home.rentAfterCents),
        }
      : null,
    locality: h.locality ?? "",
    moveYear: h.moveTo ? String(h.moveTo.year) : "",
    moveState: h.moveTo?.state ?? "",
    holdTaxable: h.hold?.taxable?.toString() ?? "",
    holdTraditional: h.hold?.traditional?.toString() ?? "",
    holdRoth: h.hold?.roth?.toString() ?? "",
    traditionalFirst: h.traditionalFirstBp == null ? "" : String(h.traditionalFirstBp / 100),
    ...(h.estate ? { estate: h.estate } : {}),
    ...(h.spendingGrowthBp != null ? { spendingGrowthBp: h.spendingGrowthBp } : {}),
    ...(h.spendingLimitCents != null ? { spendingLimitCents: h.spendingLimitCents } : {}),
    ...(h.spendingChanges?.length ? { spendingChanges: h.spendingChanges } : {}),
    ...(h.studentLoans?.length ? { studentLoans: h.studentLoans } : {}),
    ...(h.glide ? { glide: h.glide } : {}),
    ...(h.taxLaw ? { taxLaw: h.taxLaw } : {}),
    healthDetail: h.healthDetail
      ? {
          pre65: dollars(h.healthDetail.pre65Cents),
          post65: dollars(h.healthDetail.post65Cents),
          excessInflation: String(h.healthDetail.excessInflationBp / 100),
          ltcStartAge: String(h.healthDetail.ltcStartAge),
          ltcYears: String(h.healthDetail.ltcYears),
          ltcAnnual: dollars(h.healthDetail.ltcAnnualCents),
          ltcChance: String(h.healthDetail.ltcChanceBp / 100),
        }
      : { ...DEFAULT_HEALTH },
    children: (h.children ?? []).map((c) => ({
      ...(c.id ? { id: c.id } : {}),
      name: c.name,
      birthYear: String(c.birthYear),
      childcare: dollars(c.childcareCents),
      college: dollars(c.collegeCents),
      birthDate: c.birthDate ?? "",
      relationship: c.relationship ?? "",
      collegeAge: c.collegeAge?.toString() ?? "",
      collegeYears: c.collegeYears?.toString() ?? "",
    })),
  };
}

function moveOf(f: Form): { moveTo?: { year: number; state: string } } {
  const y = (f.moveYear ?? "").trim();
  const st = (f.moveState ?? "").trim().toUpperCase();
  if (!y && !st) return {};
  if (!/^\d{4}$/.test(y)) throw new Error("Move: enter the year, like 2030.");
  if (!/^[A-Z]{2}$/.test(st)) throw new Error("Move: enter the new state as two letters, like FL.");
  return { moveTo: { year: Number(y), state: st } };
}

/** The accounts held back until an age, or nothing when none is. */
export function holdOf(f: Pick<Form, "holdTaxable" | "holdTraditional" | "holdRoth">): { hold?: { taxable?: number; traditional?: number; roth?: number } } {
  const hold: { taxable?: number; traditional?: number; roth?: number } = {};
  const one = (text: string | undefined, label: string, key: "taxable" | "traditional" | "roth") => {
    const t = (text ?? "").trim();
    if (!t) return;
    if (!/^\d{1,3}$/.test(t) || Number(t) < 1 || Number(t) > 120) throw new Error(`${label}: enter an age like 60, or leave it empty.`);
    hold[key] = Number(t);
  };
  one(f.holdTaxable, "Taxable from age", "taxable");
  one(f.holdTraditional, "Traditional from age", "traditional");
  one(f.holdRoth, "Roth from age", "roth");
  return Object.keys(hold).length ? { hold } : {};
}

function money(text: string, label: string): number {
  const c = parseDollars(text);
  if (c === null) throw new Error(`${label}: enter a dollar amount.`);
  return c;
}

function year(text: string, label: string): number | null {
  const t = text.trim();
  if (t === "") return null;
  if (!/^\d{4}$/.test(t)) throw new Error(`${label}: enter a four-digit year, or leave it empty.`);
  return Number(t);
}

/** A whole number in a range, or null when left empty. */
function smallInt(text: string | undefined, label: string, min: number, max: number): number | null {
  const t = (text ?? "").trim();
  if (t === "") return null;
  const n = Number(t);
  if (!Number.isInteger(n) || n < min || n > max) throw new Error(`${label}: enter a number from ${min} to ${max}, or leave it empty.`);
  return n;
}

/** Convert the edited form back to what the engine stores; throws a readable error naming the field. */
export function fromForm(f: Form): Household {
  const people: PersonRow[] = f.people.map((p, i) => ({
    ...(p.id ? { id: p.id } : {}),
    name: p.name.trim() || `Person ${i + 1}`,
    birthDate: p.birthDate.trim(),
    retireAge: Number(p.retireAge),
    ssAnnualCents: money(p.ss, `${p.name || `Person ${i + 1}`} Social Security`),
    ...(p.relationship ? { relationship: p.relationship } : {}),
  }));
  const streams: StreamRow[] = f.streams.map((s) => {
    const label = s.label.trim() || "Income";
    return {
      ...(s.id ? { id: s.id } : {}),
      label,
      person: s.person,
      annualCents: money(s.amount, `${label} amount`),
      startYear: year(s.start, `${label} first year`),
      endYear: year(s.end, `${label} last year`),
      contributionCents: money(s.contribution, `${label} 401(k) saving`),
      ...(s.selfEmployed ? { selfEmployed: true } : {}),
      ...(s.kind ? { kind: s.kind } : {}),
      ...(money(s.match || "0", `${label} employer match`) > 0 ? { employerMatchCents: money(s.match, `${label} employer match`) } : {}),
      ...(money(s.hsa || "0", `${label} HSA saving`) > 0 ? { hsaCents: money(s.hsa, `${label} HSA saving`) } : {}),
      ...(s.growthBp ? { growthBp: s.growthBp } : {}),
      ...(s.limitCents != null ? { limitCents: s.limitCents } : {}),
      ...(s.changes?.length ? { changes: s.changes } : {}),
    };
  });
  return {
    people,
    streams,
    filing: f.filing,
    state: f.state.trim().toUpperCase(),
    spendingCents: money(f.spending, "Spending per year"),
    cashCents: money(f.cash, "Cash"),
    taxableCents: money(f.taxable, "Taxable investments"),
    traditionalCents: money(f.traditional, "Traditional 401(k)/IRA"),
    rothCents: money(f.roth, "Roth"),
    picks: f.picks,
    events: f.events,
    ...(f.replacements?.length ? { replacements: f.replacements } : {}),
    ...(f.survivor ? { survivor: f.survivor } : {}),
    spendingRule: f.spendingRule,
    withdrawalOrder: f.withdrawalOrder,
    medicare: f.medicare,
    ...(f.health ? { health: true } : {}),
    ...(money(f.giving || "0", "Charitable giving") > 0 ? { givingCents: money(f.giving, "Charitable giving") } : {}),
    ...((f.needs ?? "").trim() ? { needsCents: money(f.needs, "Needs per year") } : {}),
    ...(f.home
      ? {
          home: {
            valueCents: money(f.home.value, "Home value"),
            basisCents: money(f.home.basis, "Home purchase price"),
            mortgageBalanceCents: money(f.home.balance, "Mortgage balance"),
            mortgageRateBp: bp(f.home.rate, "Mortgage rate"),
            mortgageYearsLeft: Math.max(0, Math.round(Number(f.home.yearsLeft) || 0)),
            sellYear: year(f.home.sellYear, "Year to sell"),
            sellingCostBp: bp(f.home.sellingCost, "Selling costs"),
            replacementCostCents: money(f.home.replacement, "Cost of the next home"),
            rentAfterCents: money(f.home.rentAfter, "Rent after selling"),
          },
        }
      : {}),
    ...(f.health && JSON.stringify(f.healthDetail) !== JSON.stringify(DEFAULT_HEALTH)
      ? {
          healthDetail: {
            pre65Cents: money(f.healthDetail.pre65, "Healthcare before 65"),
            post65Cents: money(f.healthDetail.post65, "Healthcare from 65"),
            excessInflationBp: pct(f.healthDetail.excessInflation, "Healthcare cost growth", 10),
            ltcStartAge: Math.max(0, Math.round(Number(f.healthDetail.ltcStartAge) || 0)),
            ltcYears: Math.max(0, Math.round(Number(f.healthDetail.ltcYears) || 0)),
            ltcAnnualCents: money(f.healthDetail.ltcAnnual, "Long-term care cost"),
            ltcChanceBp: pct(f.healthDetail.ltcChance, "Chance of needing care", 100),
          },
        }
      : {}),
    ...(f.locality ? { locality: f.locality } : {}),
    ...(moveOf(f)),
    ...(holdOf(f)),
    ...(f.estate ? { estate: f.estate } : {}),
    ...(f.spendingGrowthBp ? { spendingGrowthBp: f.spendingGrowthBp } : {}),
    ...(f.spendingLimitCents != null ? { spendingLimitCents: f.spendingLimitCents } : {}),
    ...(f.spendingChanges?.length ? { spendingChanges: f.spendingChanges } : {}),
    ...(f.studentLoans?.length ? { studentLoans: f.studentLoans } : {}),
    ...(f.glide ? { glide: f.glide } : {}),
    ...(f.taxLaw ? { taxLaw: f.taxLaw } : {}),
    ...(f.traditionalFirst.trim() !== "" && f.people.length >= 2 ? { traditionalFirstBp: pct(f.traditionalFirst, "Pre-tax share", 100) } : {}),
    ...(f.children.length > 0
      ? {
          children: f.children.map((c, i) => {
            const name = c.name.trim() || `Child ${i + 1}`;
            const date = (c.birthDate ?? "").trim();
            if (date && !/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error(`${name} birth date: enter it as YYYY-MM-DD, or leave it empty.`);
            const by = date ? Number(date.slice(0, 4)) : year(c.birthYear, `${name} birth year`);
            if (by === null) throw new Error(`${name} birth year: enter a four-digit year.`);
            const age = smallInt(c.collegeAge, `${name} college starts at`, 14, 40);
            const yrs = smallInt(c.collegeYears, `${name} years of college`, 1, 8);
            return {
              ...(c.id ? { id: c.id } : {}),
              name,
              birthYear: by,
              childcareCents: money(c.childcare, `${name} childcare`),
              collegeCents: money(c.college, `${name} college`),
              ...(date ? { birthDate: date } : {}),
              ...(c.relationship ? { relationship: c.relationship } : {}),
              ...(age !== null ? { collegeAge: age } : {}),
              ...(yrs !== null ? { collegeYears: yrs } : {}),
            };
          }),
        }
      : {}),
  };
}

export function newPerson(): Form["people"][number] {
  return { id: "", name: "", birthDate: "", retireAge: 65, ss: "0", relationship: "" };
}

export function newStream(oneTime: boolean, thisYear: number): Form["streams"][number] {
  return oneTime
    ? { label: "Bonus", person: 0, amount: "0", start: String(thisYear + 1), end: String(thisYear + 1), contribution: "0", selfEmployed: false, kind: "", match: "0", hsa: "0" }
    : { label: "Income", person: 0, amount: "0", start: "", end: "", contribution: "0", selfEmployed: false, kind: "", match: "0", hsa: "0" };
}

/** Removing a person drops their income and re-points everyone after them. */
export function removePerson(f: Form, index: number): Form {
  return {
    ...f,
    people: f.people.filter((_, i) => i !== index),
    streams: f.streams
      .filter((s) => s.person !== index)
      .map((s) => ({ ...s, person: s.person > index ? s.person - 1 : s.person })),
  };
}

/** What an empty first and last year mean for an income of this kind (matches the planner's defaults). */
export function yearHints(kind: string): { start: string; end: string } {
  if (kind === "pension" || kind === "public_pension") return { start: "retirement", end: "for life" };
  if (kind === "military_pension" || kind === "other") return { start: "now", end: "for life" };
  return { start: "now", end: "retirement" };
}
