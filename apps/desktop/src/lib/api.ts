export interface TaxRequest {
  wagesCents: number;
  filing: "single" | "married_joint" | "married_separate" | "head_of_household";
  state: string;
  /** Net capital gains (a loss is negative). */
  shortTermGainsCents?: number;
  longTermGainsCents?: number;
  /** Itemized deductions for the year: deductible mortgage interest, PMI, property tax, other. */
  mortgageInterestCents?: number;
  pmiCents?: number;
  propertyTaxCents?: number;
  otherItemizedCents?: number;
}
export interface TaxEstimate {
  federalCents: number;
  stateCents: number;
  ficaCents: number;
  totalCents: number;
  effectiveRate: number;
  marginalRate: number;
  stateIsEstimate: boolean;
  itemizedCents?: number;
  itemizes?: boolean;
}

import { shellReporter, wrapInvoke } from "./clientLog";
import { notifying } from "./dataChanges.svelte";

export type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/** True when running inside the Tauri shell (as opposed to a plain browser during UI development). */
export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function tauriInvoke(): Promise<Invoke> {
  const mod = await import("@tauri-apps/api/core");
  const raw = mod.invoke as Invoke;
  // Failed commands land in Golden's local log (command name and error text only), and every
  // successful write tells the open screens what changed so they refresh at once.
  return notifying(wrapInvoke(raw, shellReporter(raw)));
}

export async function estimateTax(req: TaxRequest, invoke?: Invoke): Promise<TaxEstimate> {
  const call = invoke ?? (inTauri() ? await tauriInvoke() : null);
  if (!call) throw new Error("The tax engine runs inside the Golden desktop app.");
  return (await call("estimate_tax", { req })) as TaxEstimate;
}

export interface QuickPlanRequest {
  currentYear: number;
  age: number;
  retireAge: number;
  filing: TaxRequest["filing"];
  state: string;
  salaryCents: number;
  contributionCents: number;
  spendingCents: number;
  cashCents: number;
  taxableCents: number;
  traditionalCents: number;
  rothCents: number;
  ssAnnualCents: number;
  picks: Record<string, string>;
  runs?: number;
}
export interface YearPoint {
  year: number;
  age: number;
  balanceCents: number;
  spendingCents: number;
  taxesCents: number;
  /** Balance percentiles across the simulated runs. */
  p10Cents?: number;
  p50Cents?: number;
  p90Cents?: number;
  /** Income on the return, income tax on it and the federal rate on the next dollar. */
  agiCents?: number;
  incomeTaxCents?: number;
  marginalRate?: number;
  /** Where the year's money came from. */
  earnedCents?: number;
  socialSecurityCents?: number;
  withdrawalsCents?: number;
  rmdCents?: number;
  medicareCents?: number;
}
export interface HistogramBin {
  fromCents: number;
  toCents: number;
  count: number;
}
export interface Milestone {
  key: string;
  label: string;
  year: number;
  age: number;
}
export interface QuickPlanResult {
  successRate: number;
  depletedYear: number | null;
  p10Cents: number;
  p50Cents: number;
  p90Cents: number;
  years: YearPoint[];
  histogram?: HistogramBin[];
  runs?: number;
  seed?: number;
  realReturn: number;
  volatility: number;
  horizonAge: number;
  ssClaimAge: number;
  milestones?: Milestone[];
  legacy?: Legacy;
  alerts?: Alert[];
  selfEmployedLimits?: SelfEmployedLimit[];
}

export interface SelfEmployedLimit {
  label: string;
  netEarningsCents: number;
  solo401kCents: number;
  sepIraCents: number;
  savingCents: number;
}

export interface Alert {
  key: string;
  severity: "good" | "info" | "warn" | "danger";
  message: string;
}

export interface Legacy {
  grossCents: number;
  exemptionCents: number;
  estateTaxCents: number;
  inheritedIraPerYearCents: number;
  heirIncomeTaxCents: number;
  netToHeirsCents: number;
}

export async function quickPlan(req: QuickPlanRequest, invoke?: Invoke): Promise<QuickPlanResult> {
  const call = invoke ?? (inTauri() ? await tauriInvoke() : null);
  if (!call) throw new Error("The planning engine runs inside the Golden desktop app.");
  return (await call("quick_plan", { req })) as QuickPlanResult;
}

export interface ImportReport {
  account: string;
  parsed: number;
  added: number;
  skippedDuplicates: number;
  uncategorized: number;
  totalCents: number;
  periodEnd: string | null;
  filedAs: string | null;
  statementBalanceCents?: number | null;
  balanceAfterCents?: number | null;
  reconciled?: boolean | null;
  differenceCents?: number | null;
}
export interface AccountRow {
  id: number;
  name: string;
  kind: string;
  balanceCents: number;
  openingCents: number;
  /** CSV files print charges as positive amounts: null detects it per file. */
  amountsReversed: boolean | null;
  /** The side its lines count on unless moved by hand. */
  side: Side;
  /** "joint" or the id of the household person whose account it is. */
  owner?: string;
  /** Its account group, such as "Kids" or "Rental". */
  group?: string | null;
  /** What a partner's copy receives with household sync. */
  visibility?: "shared" | "balance" | "private";
}
export type Side = "personal" | "business";
/** A side, or "all" for the whole household. */
export type SideFilter = Side | "all";
export interface PeriodRow {
  period: string;
  incomeCents: number;
  spendingCents: number;
  netCents: number;
  count: number;
}
export interface CategoryRow {
  category: string;
  cents: number;
}

async function resolve(invoke?: Invoke): Promise<Invoke> {
  const call = invoke ? notifying(invoke) : inTauri() ? await tauriInvoke() : null;
  if (!call) throw new Error("Your data lives in the Golden desktop app.");
  return call;
}
/** The invoke to use: the one given (tests), else Tauri's. */
export const resolveInvoke = resolve;

/** Running spending through this month next to last month, for the Overview chart. */
export interface SpendingPace {
  thisMonth: string;
  lastMonth: string;
  thisDays: number[];
  lastDays: number[];
  thisTotal: number;
  lastSameDay: number;
  lastTotal: number;
}
export async function spendingPace(today: string, invoke?: Invoke): Promise<SpendingPace> {
  return (await (await resolve(invoke))("spending_pace", { today })) as SpendingPace;
}

export async function logFolder(invoke?: Invoke): Promise<string | null> {
  const f = await (await resolve(invoke))("log_folder");
  return typeof f === "string" ? f : null;
}
export async function osNotify(count: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("os_notify", { count });
}
export async function logTail(lines: number, invoke?: Invoke): Promise<string> {
  return String(await (await resolve(invoke))("log_tail", { lines }));
}

export async function importStatement(bytes: Uint8Array, account: string, kind: string, invoke?: Invoke): Promise<ImportReport> {
  const call = await resolve(invoke);
  return (await call("import_statement", { bytes: Array.from(bytes), account, kind })) as ImportReport;
}
export async function listAccounts(invoke?: Invoke): Promise<AccountRow[]> {
  return (await (await resolve(invoke))("accounts")) as AccountRow[];
}
export async function cashFlow(from: string, to: string, grain: string, invoke?: Invoke): Promise<PeriodRow[]> {
  return (await (await resolve(invoke))("cash_flow", { from, to, grain })) as PeriodRow[];
}
export async function categories(day: string, grain: string, income: boolean, invoke?: Invoke): Promise<CategoryRow[]> {
  return (await (await resolve(invoke))("categories", { day, grain, income })) as CategoryRow[];
}
/** Cash flow for one side; with the business switch off every side shows the whole household. */
export async function sideCashFlow(from: string, to: string, grain: string, side: SideFilter, invoke?: Invoke): Promise<PeriodRow[]> {
  return (await (await resolve(invoke))("cash_flow", { from, to, grain, side })) as PeriodRow[];
}
export async function sideCategories(day: string, grain: string, income: boolean, side: SideFilter, invoke?: Invoke): Promise<CategoryRow[]> {
  return (await (await resolve(invoke))("categories", { day, grain, income, side })) as CategoryRow[];
}
export async function businessEnabled(invoke?: Invoke): Promise<boolean> {
  return Boolean(await (await resolve(invoke))("business_enabled"));
}
export async function setBusinessEnabled(on: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_business_enabled", { on });
}
export async function setAccountSide(accountId: number, side: Side, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_account_side", { accountId, side });
}
/**
 * Put a line on a side by hand; "" makes it follow its account again. With `remember`, the
 * merchant goes on that side from now on; returns how many of its other lines moved too.
 */
export async function setTxnSide(id: number, side: Side | "", remember = false, invoke?: Invoke): Promise<number> {
  return Number((await (await resolve(invoke))("set_txn_side", { id, side, remember })) ?? 0);
}
/** Someone who can own an account or transaction: a household person, or "joint". */
export interface OwnerChoice {
  id: string;
  label: string;
}
export async function ownerChoices(invoke?: Invoke): Promise<OwnerChoice[]> {
  return ((await (await resolve(invoke))("owner_choices")) ?? []) as OwnerChoice[];
}
export async function setAccountOwner(accountId: number, owner: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_account_owner", { accountId, owner });
}
/** Give a line its own owner; null makes it follow its account again. */
export async function setTxnOwner(id: number, owner: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_txn_owner", { id, owner });
}
/** One owner per split part, in order; null follows the line. */
export async function setSplitOwners(id: number, owners: (string | null)[], invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_split_owners", { id, owners });
}
export interface SideSuggestion {
  id: number;
  day: string;
  payee: string;
  amountCents: number;
  account: string;
  reason: string;
}
/** Lines that look like business but count as Personal until you answer. */
export async function sideSuggestions(invoke?: Invoke): Promise<SideSuggestion[]> {
  return ((await (await resolve(invoke))("side_suggestions")) ?? []) as SideSuggestion[];
}

export interface ScheduleCLine {
  line: string;
  label: string;
  cents: number;
  deductibleCents: number;
  categories: CategoryRow[];
}
export interface ScheduleC {
  year: number;
  grossReceiptsCents: number;
  income: CategoryRow[];
  lines: ScheduleCLine[];
  expensesCents: number;
  netProfitCents: number;
}
export interface LineChoice { line: string; label: string }
export interface TaxOnProfit {
  profitCents: number;
  seTaxCents: number;
  federalCents: number;
  stateCents: number;
  totalCents: number;
  perQuarterCents: number;
  nextFederalCents: number;
  nextStateCents: number;
  leftCents: number;
  householdFederalCents: number;
  requiredFederalCents: number;
  safeHarborUsed: boolean;
  under1000: boolean;
}
export interface PriorYearTax { totalTaxCents: number; agiCents: number }
/** Last year's total tax and AGI, for the safe harbor; null forgets them. */
export async function setPriorYearTax(prior: PriorYearTax | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_prior_year_tax", { prior });
}
export interface QuarterlyEstimate {
  year: number;
  daysCounted: number;
  profitSoFarCents: number;
  fromTransactions: TaxOnProfit;
  fromPlan: TaxOnProfit | null;
  wagesCents: number;
  nextDue: string;
  nextPayment: number;
  paidFederalCents: number;
  paidStateCents: number;
  withheldFederalCents: number | null;
  priorYear: PriorYearTax | null;
  safeHarborRate: number | null;
  stateIsEstimate: boolean;
}
export type TaxKind = "federal" | "state";
export interface EstPayment { id: number; year: number; day: string; cents: number; kind: TaxKind; txnId?: number }
export interface FoundPayment { txnId: number; day: string; payee: string; cents: number; kind: TaxKind }
export async function estimatedPayments(year: number, invoke?: Invoke): Promise<EstPayment[]> {
  return ((await (await resolve(invoke))("estimated_payments", { year })) ?? []) as EstPayment[];
}
/** Record a payment for the tax year; with txnId, count that statement line (once only). */
export async function addEstimatedPayment(year: number, day: string, cents: number, kind: TaxKind, txnId: number | null = null, invoke?: Invoke): Promise<EstPayment> {
  return (await (await resolve(invoke))("add_estimated_payment", { year, day, cents, kind, txnId })) as EstPayment;
}
export async function removeEstimatedPayment(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("remove_estimated_payment", { id });
}
/** Statement lines that look like tax payments and are not counted yet. */
export async function foundEstimatedPayments(year: number, invoke?: Invoke): Promise<FoundPayment[]> {
  return ((await (await resolve(invoke))("found_estimated_payments", { year })) ?? []) as FoundPayment[];
}
/** Business income and spending for a year, on Schedule C lines. */
export async function scheduleC(year: number, invoke?: Invoke): Promise<ScheduleC> {
  return (await (await resolve(invoke))("schedule_c", { year })) as ScheduleC;
}
export async function scheduleCLines(invoke?: Invoke): Promise<LineChoice[]> {
  return ((await (await resolve(invoke))("schedule_c_lines")) ?? []) as LineChoice[];
}
/** Put a category on a Schedule C line; an empty line goes back to the one its name suggests. */
export async function setScheduleCLine(category: string, line: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_schedule_c_line", { category, line: line || null });
}
export async function quarterlyEstimate(invoke?: Invoke): Promise<QuarterlyEstimate> {
  return (await (await resolve(invoke))("quarterly_estimate")) as QuarterlyEstimate;
}
export interface PlanFromBooks {
  from: string;
  to: string;
  monthsWithData: number;
  spendingCents: number | null;
  planSpendingCents: number;
  businessProfitCents: number | null;
  planBusinessCents: number | null;
  business: boolean;
}
/** What the last 12 full months of statements say the plan's spending and business income are. */
export async function planFromBooks(invoke?: Invoke): Promise<PlanFromBooks> {
  return (await (await resolve(invoke))("plan_from_books")) as PlanFromBooks;
}
export async function useBooksSpending(invoke?: Invoke): Promise<number> {
  return Number(await (await resolve(invoke))("use_books_spending"));
}
export async function useBooksBusiness(invoke?: Invoke): Promise<number> {
  return Number(await (await resolve(invoke))("use_books_business"));
}

export interface LicenseStatus {
  state: "trial" | "licensed" | "expired";
  daysLeft: number | null;
  canEdit: boolean;
  plaidActive: boolean;
}
export async function licenseStatus(invoke?: Invoke): Promise<LicenseStatus> {
  return (await (await resolve(invoke))("license_status")) as LicenseStatus;
}
/** What happened when a golden://activate link (from the purchase email) was opened. */
export interface LicenseLinkResult {
  ok: boolean;
  message: string;
}
type Listen = (event: string, handler: (e: { payload: LicenseLinkResult }) => void) => Promise<() => void>;
/** Call `handler` whenever the app activated (or failed to activate) a licence from an emailed link. Returns a stop function. */
export async function onLicenseLink(handler: (r: LicenseLinkResult) => void, listen?: Listen): Promise<() => void> {
  let on = listen;
  if (!on) {
    if (!inTauri()) return () => {};
    on = (await import("@tauri-apps/api/event")).listen as unknown as Listen;
  }
  return on("license-link", (e) => handler(e.payload));
}
export async function activateLicense(token: string, invoke?: Invoke): Promise<LicenseStatus> {
  return (await (await resolve(invoke))("activate_license", { token })) as LicenseStatus;
}

export interface PersonRow {
  /** Stable id (given on first save); accounts and transactions name their owner by it. */
  id?: string;
  name: string;
  birthDate: string;
  retireAge: number;
  ssAnnualCents: number;
  /** "self", "spouse" or "partner"; missing means self for the first person, spouse after. */
  relationship?: string;
}
export interface StreamRow {
  /** Stable id the engine gives the item, so alternate plans can name it. */
  id?: string;
  label: string;
  person: number;
  annualCents: number;
  startYear: number | null;
  endYear: number | null;
  contributionCents: number;
  /** Business income: self-employment tax instead of FICA, and the QBI deduction. */
  selfEmployed?: boolean;
  /** "pension", "public_pension" (government work), "military_pension" (military retired pay) or "other" for income without payroll tax; empty for a job. */
  kind?: string;
  employerMatchCents?: number;
  hsaCents?: number;
  /** Yearly growth above inflation in hundredths of a percent; missing keeps pace with inflation. */
  growthBp?: number;
  /** Growth stops at this yearly amount (a ceiling, or a floor when shrinking). */
  limitCents?: number;
  /** Steps up or down in chosen years. */
  changes?: ChangeRow[];
}
/** A change to an amount in one year; empty parts leave that part alone. */
export interface ChangeRow {
  year: number;
  /** From this year the amount is this, per year (today's dollars). */
  setCents?: number;
  /** One-off change in hundredths of a percent: 1000 is +10%, -2500 is -25%. */
  stepBp?: number;
  /** Yearly growth above inflation from the next year on, in hundredths of a percent. */
  growthBp?: number;
  note?: string;
}
export interface HomeRow {
  valueCents: number;
  basisCents: number;
  mortgageBalanceCents: number;
  /** Hundredths of a percent: 450 is 4.5%. */
  mortgageRateBp: number;
  mortgageYearsLeft: number;
  sellYear?: number | null;
  sellingCostBp: number;
  replacementCostCents: number;
  rentAfterCents: number;
}
export interface Household {
  people: PersonRow[];
  streams: StreamRow[];
  filing: TaxRequest["filing"];
  state: string;
  spendingCents: number;
  cashCents: number;
  taxableCents: number;
  traditionalCents: number;
  rothCents: number;
  picks: Record<string, string>;
  /** Planned one-off costs (positive) or untaxed inflows (negative); set by the what-if chat. */
  events?: EventRow[];
  spendingRule?: string;
  withdrawalOrder?: string;
  medicare?: boolean;
  /** Add estimated healthcare and long-term care costs. */
  health?: boolean;
  /** Yearly charitable giving, part of spending. */
  givingCents?: number;
  /** Yearly spending on needs: guardrails and the 4% rule never cut below it. */
  needsCents?: number;
  /** The home, with a mortgage and an optional sale. */
  home?: HomeRow | null;
  /** Children: childcare, college and the child tax credit. */
  children?: ChildRow[];
  /** Key of a city or county income tax, such as "nyc". */
  locality?: string;
  /** A planned move to another state: its income tax applies from that year. */
  moveTo?: { year: number; state: string };
  /** The first person's age before which each kind of account is left alone. */
  hold?: { taxable?: number; traditional?: number; roth?: number };
  /** Heirs and giving for the estate report (edited there, carried through other screens). */
  estate?: EstateSettings;
  /** Your own healthcare figures instead of the built-in estimates. */
  healthDetail?: HealthRow;
  /** First person's share of the pre-tax balance in basis points; missing means split by pay. */
  traditionalFirstBp?: number | null;
  /** Purchases that come back every few years: a car, a roof, appliances. */
  replacements?: ReplacementRow[];
  /** A partner's death at a chosen age; `on` counts it in this plan. */
  survivor?: SurvivorRow | null;
  /** Everyday spending growth above inflation, hundredths of a percent; missing keeps pace with inflation. */
  spendingGrowthBp?: number;
  /** Spending stops growing (or falling) at this yearly amount. */
  spendingLimitCents?: number;
  /** Everyday spending stepping up or down in chosen years. */
  spendingChanges?: ChangeRow[];
  /** Student loans and how they are repaid. */
  studentLoans?: StudentLoanRow[];
  /** Stocks falling with age; missing or off keeps the fixed 60/40 assumption. */
  glide?: GlideRow;
  /** A what-if federal tax change from a future year. */
  taxLaw?: TaxLawRow;
}
/** Surviving partner settings; a missing field means Golden's default assumption. */
export interface SurvivorRow {
  on?: boolean;
  /** Index into people of the partner who dies. */
  person?: number;
  deathAge?: number;
  spendingBp?: number;
  pensionBp?: number;
  finalCents?: number;
  insuranceCents?: number;
}
export interface SurvivorYear {
  year: number;
  age: number;
  socialSecurityCents: number;
  spendingCents: number;
  taxesCents: number;
  balanceCents: number;
}
export interface SurvivorCase {
  key: string;
  label: string;
  dies: number | null;
  deathYear: number | null;
  deathAge: number | null;
  survivor: string | null;
  successRate: number;
  depletedYear: number | null;
  finalCents: number;
  socialSecurityAfterCents: number;
  spendingAfterCents: number;
  taxesAfterCents: number;
  filingAfter: string;
  insuranceNeededCents: number;
  years: SurvivorYear[];
}
export interface SurvivorOutlook {
  settings: SurvivorRow;
  /** Settings that are Golden's assumptions: deathAge, spendingBp, pensionBp, finalCents. */
  assumed: string[];
  assumedPartner: boolean;
  partners: string[];
  inPlan: boolean;
  cases: SurvivorCase[];
}
/** A purchase that repeats every few years, in today's dollars (see fin_app::household). */
export interface ReplacementRow {
  /** Stable id the engine gives the item, so alternate plans can name it. */
  id?: string;
  label: string;
  /** One purchase, after any trade-in or sale of the old one. */
  cents: number;
  everyYears: number;
  /** Year of the next purchase; missing means one cycle from now. */
  firstYear?: number;
  /** The first person's age after which it is no longer bought; missing means for life. */
  endAge?: number;
  /** Price growth above inflation in basis points a year; missing means it keeps pace. */
  growthBp?: number;
  /** Switched off: kept in the list but left out of the plan. */
  off?: boolean;
}
/** A student loan in the plan (see fin_app::student_loans). */
export interface StudentLoanRow {
  id?: string;
  name: string;
  person: number;
  balanceCents: number;
  /** Hundredths of a percent; missing means the 2026-27 undergraduate rate (6.52%). */
  rateBp?: number;
  /** standard, tiered_standard, graduated, extended, ibr, ibr_old, paye, icr, rap or private. */
  plan: string;
  paymentCents?: number;
  monthsLeft?: number;
  repayFrom?: number;
  pslf?: boolean;
  pslfUntil?: number;
  pslfDone?: number;
  idrDone?: number;
  extraCents?: number;
  /** The household's spending figure already includes this payment. */
  inSpending?: boolean;
  /** The balance-sheet debt it came from, by name. */
  account?: string;
}
export interface LoanYear { year: number; paidCents: number; interestCents: number; helpCents: number; endBalanceCents: number; forgivenCents: number; taxableForgivenCents: number; plan: string; monthlyCents: number }
export interface LoanSchedule { years: LoanYear[]; paidOffYear: number | null; forgivenYear: number | null; forgivenBy: "pslf" | "idr" | null; forgivenCents: number; taxableForgivenCents: number; totalPaidCents: number; totalInterestCents: number; firstMonthlyCents: number }
export interface LoanPlanOption { plan: string; firstMonthlyCents: number; totalPaidCents: number; paidOffYear: number | null; forgivenYear: number | null; forgivenBy: string | null; forgivenCents: number; taxableForgivenCents: number; costCents: number }
export interface LoanView { id: string; name: string; plan: string; schedule: LoanSchedule; compare: LoanPlanOption[]; taxEstimateCents: number }
export interface LoanCandidate { name: string; balanceCents: number; rateBp: number | null; paymentCents: number | null; monthsLeft: number | null }
export interface HealthRow {
  pre65Cents: number;
  post65Cents: number;
  excessInflationBp: number;
  ltcStartAge: number;
  ltcYears: number;
  ltcAnnualCents: number;
  ltcChanceBp: number;
}
export interface ChildRow {
  /** Stable id the engine gives the item, so alternate plans can name it. */
  id?: string;
  name: string;
  birthYear: number;
  childcareCents: number;
  collegeCents: number;
  /** Full birth date (YYYY-MM-DD) when known; its year wins over birthYear. */
  birthDate?: string;
  /** "child", "grandchild" or "dependent"; missing means child. */
  relationship?: string;
  /** Age college starts; missing means 18. */
  collegeAge?: number;
  /** Years of college paid for; missing means 4. */
  collegeYears?: number;
}
/** One dated step on the family timeline (see fin_app::family). */
export interface LifeEvent {
  key: string;
  whoId: string;
  who: string;
  kind: "adult" | "child";
  label: string;
  year: number;
  age: string;
  date?: string;
}
export interface EventRow {
  /** Stable id the engine gives the item, so alternate plans can name it. */
  id?: string;
  label: string;
  year: number;
  cents: number;
  /** Switched off: kept in the list but left out of the plan. */
  off?: boolean;
  /** Pay a cost from this kind of account first; missing follows the withdrawal order. */
  payFrom?: PayFrom;
}
export type PayFrom = "cash" | "taxable" | "traditional" | "roth";
export interface OptionRow {
  label: string;
  value: number;
  likelihood: number;
  probability: number;
  source: string;
}
export interface AssumptionRow {
  key: string;
  options: OptionRow[];
  active: string;
  picked: boolean;
}
export async function getHousehold(invoke?: Invoke): Promise<Household> {
  return (await (await resolve(invoke))("household")) as Household;
}
/**
 * Save the household. Pass `loaded`, the household as the screen read it, so only what the
 * screen changed is saved: an older copy never overwrites details saved elsewhere since.
 */
export async function saveHousehold(household: Household, invoke?: Invoke, loaded?: Household | null): Promise<void> {
  await (await resolve(invoke))("save_household", loaded ? { household, loaded } : { household });
}
/** The plan with both partners and with each one dying at the chosen age. */
export async function survivorOutlook(invoke?: Invoke): Promise<SurvivorOutlook> {
  return (await (await resolve(invoke))("survivor_outlook")) as SurvivorOutlook;
}
/** Save surviving-partner settings in the plan being viewed; null goes back to the defaults. */
export async function saveSurvivor(row: SurvivorRow | null, invoke?: Invoke): Promise<SurvivorOutlook> {
  return (await (await resolve(invoke))("save_survivor", { row })) as SurvivorOutlook;
}
export async function studentLoansView(invoke?: Invoke): Promise<LoanView[]> {
  return (await (await resolve(invoke))("student_loans_view")) as LoanView[];
}
export async function studentLoanCandidates(invoke?: Invoke): Promise<LoanCandidate[]> {
  return (await (await resolve(invoke))("student_loan_candidates")) as LoanCandidate[];
}
export async function familyTimeline(invoke?: Invoke): Promise<LifeEvent[]> {
  return (await (await resolve(invoke))("family_timeline")) as LifeEvent[];
}
export async function setPick(key: string, label: string, invoke?: Invoke): Promise<Household> {
  return (await (await resolve(invoke))("set_pick", { key, label })) as Household;
}
export interface RefineItem {
  key: string;
  area: "market" | "retirement" | "spending" | "health" | "income";
  label: string;
  value: string;
  why: string;
  /** "assumed" needs a look; "kept" was looked at; "yours" was set by you. */
  status: "assumed" | "kept" | "yours";
  /** For assumptions with options: the key for setPick. */
  pickKey?: string;
}
export interface Refine {
  example: boolean;
  items: RefineItem[];
  toReview: number;
}
/** Every value the plan assumed for you, assumed ones first. */
export async function refinePlan(invoke?: Invoke): Promise<Refine> {
  return (await (await resolve(invoke))("refine_plan")) as Refine;
}
export async function keepAssumption(key: string, invoke?: Invoke): Promise<Refine> {
  return (await (await resolve(invoke))("keep_assumption", { key })) as Refine;
}
export async function keepAllAssumptions(invoke?: Invoke): Promise<Refine> {
  return (await (await resolve(invoke))("keep_all_assumptions")) as Refine;
}
export interface PlanSummary {
  sentence: string;
  tone: "good" | "ok" | "bad";
  successRate: number;
  horizonAge: number;
  monthlySpendingCents: number;
  retireAge: number | null;
  example: boolean;
}
/** The saved plan in one sentence. */
export async function planSummary(invoke?: Invoke): Promise<PlanSummary> {
  return (await (await resolve(invoke))("plan_summary")) as PlanSummary;
}
export interface PlanGap {
  key: string;
  title: string;
  detail: string;
  /** The sidebar page that fixes it. */
  page: string;
  /** The field on that page, by its label. */
  field?: string;
  weight: "high" | "normal";
}
export interface PlanCheck {
  complete: boolean;
  gaps: PlanGap[];
  looksGood: string[];
  summary: string;
}
/** Is my plan complete? What it's missing, each with where to fix it. */
export async function planCheck(invoke?: Invoke): Promise<PlanCheck> {
  return (await (await resolve(invoke))("plan_check")) as PlanCheck;
}
export interface Prefill {
  cashCents: number;
  taxableCents: number;
  traditionalCents: number;
  rothCents: number;
  accounts: { name: string; bucket: "cash" | "taxable" | "traditional" | "roth"; cents: number }[];
  spendingCents: number | null;
  spendingMonths: number;
  debtsCents: number;
}
/** What Golden already knows from accounts and statements, for the setup interview. */
export async function interviewPrefill(invoke?: Invoke): Promise<Prefill> {
  return (await (await resolve(invoke))("interview_prefill")) as Prefill;
}
/** Whether the household is the person's own (false while the example is shown). */
export async function householdIsSaved(invoke?: Invoke): Promise<boolean> {
  return Boolean(await (await resolve(invoke))("household_is_saved"));
}
/** True until the person has entered a plan with money in it: plan screens show a setup prompt. */
export async function planNeedsSetup(invoke?: Invoke): Promise<boolean> {
  return Boolean(await (await resolve(invoke))("plan_needs_setup"));
}
/** Run a household without saving it (live results while answering). */
export async function previewHousehold(household: Household, runs = 200, invoke?: Invoke): Promise<QuickPlanResult> {
  return (await (await resolve(invoke))("preview_household", { household, runs })) as QuickPlanResult;
}
export async function getAssumptions(invoke?: Invoke): Promise<AssumptionRow[]> {
  return (await (await resolve(invoke))("assumptions")) as AssumptionRow[];
}
export interface SafeSpend {
  target: number;
  spendingCents: number;
  currentCents: number;
  nothingSafe: boolean;
  capped: boolean;
}

export async function safeSpend(target: number, invoke?: Invoke): Promise<SafeSpend> {
  return (await (await resolve(invoke))("safe_spend", { target })) as SafeSpend;
}

export interface RothRow {
  label: string;
  convertedCents: number;
  lifetimeTaxCents: number;
  finalBalanceCents: number;
  legacyCents: number;
  successRate: number;
  depletedYear: number | null;
}

export async function rothExplore(untilAge: number, invoke?: Invoke): Promise<RothRow[]> {
  return (await (await resolve(invoke))("roth_explore", { untilAge })) as RothRow[];
}

export interface SsRow {
  claimAge: number;
  annualCents: number[];
  lifetimeCents: number;
  legacyCents: number;
  successRate: number;
  depletedYear: number | null;
}
export interface SsExplore {
  rows: SsRow[];
  breakEvens: { earlier: number; later: number; age: number | null }[];
}

export async function ssExplore(invoke?: Invoke): Promise<SsExplore> {
  return (await (await resolve(invoke))("ss_explore")) as SsExplore;
}

export interface BacktestWindow {
  startYear: number;
  succeeded: boolean;
  finalCents: number;
  depletedYear: number | null;
  annualisedReturn: number;
}
export interface BacktestResult {
  stockShare: number;
  years: number;
  successRate: number;
  firstYear: number;
  lastYear: number;
  windows: BacktestWindow[];
  worst: number[];
}

export interface StressRow {
  key: string;
  name: string;
  what: string;
  succeeded: boolean;
  depletedYear: number | null;
  finalCents: number;
}
export interface StressResult {
  retireYear: number;
  baseReturn: number;
  rows: StressRow[];
}
/** The saved plan through a crash at retirement, a lost decade and other bad stretches. */
export async function stressTest(invoke?: Invoke): Promise<StressResult> {
  return (await (await resolve(invoke))("stress_test")) as StressResult;
}
export interface TaxPlanRow {
  withdrawalOrder: string;
  conversion: string;
  lifetimeTaxCents: number;
  legacyCents: number;
  successRate: number;
  current: boolean;
}
export interface TaxPlanSearch {
  rows: TaxPlanRow[];
  tried: number;
}
/** Every withdrawal order with every Roth conversion strategy, most after-tax legacy first. */
export async function taxPlanSearch(untilAge: number, invoke?: Invoke): Promise<TaxPlanSearch> {
  return (await (await resolve(invoke))("tax_plan_search", { untilAge })) as TaxPlanSearch;
}
export async function backtest(stockShare: number, invoke?: Invoke): Promise<BacktestResult> {
  return (await (await resolve(invoke))("backtest", { stockShare })) as BacktestResult;
}

export interface MixRow {
  stockShare: number;
  successRate: number;
  worstYear: number;
  worstFinalCents: number;
  medianFinalCents: number;
}
export async function backtestCompare(shares: number[], invoke?: Invoke): Promise<MixRow[]> {
  return (await (await resolve(invoke))("backtest_compare", { shares })) as MixRow[];
}

export interface BootstrapResult {
  successRate: number;
  p10Cents: number;
  p50Cents: number;
  p90Cents: number;
  runs: number;
  blockYears: number;
  stockShare: number;
}

export async function bootstrap(stockShare: number, blockYears: number, runs: number, invoke?: Invoke): Promise<BootstrapResult> {
  return (await (await resolve(invoke))("bootstrap", { stockShare, blockYears, runs })) as BootstrapResult;
}

export async function runPlan(runs: number, invoke?: Invoke): Promise<QuickPlanResult> {
  return (await (await resolve(invoke))("run_plan", { runs })) as QuickPlanResult;
}

export type Change =
  | { kind: "setPick"; key: string; label: string }
  | { kind: "retireAt"; person: number; age: number }
  | { kind: "spending"; cents: number }
  | { kind: "moveTo"; state: string }
  | { kind: "oneTime"; label: string; person: number; cents: number; year: number }
  | { kind: "raise"; person: number; bp: number }
  | { kind: "plannedCost"; label: string; cents: number; year: number }
  | { kind: "setBalance"; account: "cash" | "taxable" | "traditional" | "roth"; cents: number }
  | { kind: "spendingRule"; rule: "fixed" | "guardrails" | "percent" | "vpw" }
  | { kind: "withdrawalOrder"; order: "standard" | "traditional_first" | "roth_first" | "blended" }
  | {
      kind: "income";
      label: string;
      person: number;
      cents: number;
      incomeKind: "pension" | "public_pension" | "military_pension" | "other";
      startYear: number | null;
    };

export interface WhatIfReply {
  understood: boolean;
  message: string;
  changes: Change[];
  descriptions: string[];
  before: QuickPlanResult | null;
  after: QuickPlanResult | null;
}
export async function whatIf(text: string, runs: number, invoke?: Invoke, on?: number): Promise<WhatIfReply> {
  return (await (await resolve(invoke))("whatif", { text, runs, on: on ?? null })) as WhatIfReply;
}
export async function keepWhatIf(changes: Change[], invoke?: Invoke): Promise<Household> {
  return (await (await resolve(invoke))("keep_whatif", { changes })) as Household;
}

export async function importFile(name: string, bytes: Uint8Array, account: string, kind: string, invoke?: Invoke): Promise<ImportReport> {
  const call = await resolve(invoke);
  return (await call("import_file", { name, bytes: Array.from(bytes), account, kind })) as ImportReport;
}
export interface ColumnPick {
  date: number | null;
  description: number | null;
  amount: number | null;
  debit: number | null;
  credit: number | null;
}
export interface CsvPreview {
  headers: string[];
  rows: string[][];
  guess: ColumnPick;
}
/** The first rows of a CSV with Golden's guess at which column is which. */
export async function csvPreview(bytes: Uint8Array, invoke?: Invoke): Promise<CsvPreview> {
  return (await (await resolve(invoke))("csv_preview", { bytes: Array.from(bytes) })) as CsvPreview;
}
/** Import a CSV using the columns the person picked. */
export async function importFileMapped(name: string, bytes: Uint8Array, account: string, kind: string, pick: ColumnPick, invoke?: Invoke): Promise<ImportReport> {
  return (await (await resolve(invoke))("import_file_mapped", { name, bytes: Array.from(bytes), account, kind, pick })) as ImportReport;
}
export async function libraryFolder(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("library_folder")) as string | null;
}

export interface TxnRow {
  id: number;
  day: string;
  payee: string;
  memo: string;
  amountCents: number;
  category: string | null;
  account: string;
  note: string;
  tags: string[];
  splits: { category: string; cents: number; side?: string }[];
  /** A purchase and its full refund are paired and both left out of spending and income. */
  refunded?: boolean;
  partialRefund?: boolean;
  /** The side the line counts on. */
  side?: Side;
  /** The side was set by hand on this line rather than coming from its account. */
  sideByHand?: boolean;
  /** "joint" or the household person id this line belongs to. */
  owner?: string;
  /** The owner was set on this line by hand rather than coming from its account. */
  ownerByHand?: boolean;
  /** The merchant name shown instead of the bank's text, when one was set (by hand or a rule). */
  merchant?: string;
  /** Left out of spending, income and budgets; still counts in the balance. */
  hidden?: boolean;
  /** Kept private from a household partner: their copy sees only its date, amount and account. */
  private?: boolean;
  /** Entered by hand; no statement or bank copy has arrived for it yet. */
  byHand?: boolean;
}
export interface CategoryUndo {
  id: number;
  previous: string | null;
  also: number[];
  rulesBefore: unknown[] | null;
  /** Its own side before a business category moved it ("" = followed its account). */
  sideBefore?: string;
}
export interface Recategorized {
  category: string;
  /** Filed under a business category, so the line moved to the Business side. */
  movedToBusiness?: boolean;
  alsoUpdated: number;
  undo?: CategoryUndo;
}
/** Put back what one setCategory changed (the line, lines it filed, and the learned merchant). */
export async function undoCategory(undo: CategoryUndo, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("undo_category", { undo });
}
export async function listTransactions(from: string, to: string, onlyUncategorized: boolean, invoke?: Invoke): Promise<TxnRow[]> {
  return (await (await resolve(invoke))("transactions", { from, to, onlyUncategorized })) as TxnRow[];
}
/** Every line in the range, with no 500-line cap; for totals. */
export async function listAllTransactions(from: string, to: string, invoke?: Invoke): Promise<TxnRow[]> {
  return (await (await resolve(invoke))("all_transactions", { from, to })) as TxnRow[];
}
export async function categoryChoices(invoke?: Invoke): Promise<string[]> {
  return (await (await resolve(invoke))("category_choices")) as string[];
}
export async function setCategory(id: number, category: string, remember: boolean, invoke?: Invoke): Promise<Recategorized> {
  return (await (await resolve(invoke))("set_category", { id, category, remember })) as Recategorized;
}
export async function setNoteTags(id: number, note: string, tags: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_note_tags", { id, note, tags });
}
export async function setSplits(id: number, parts: { category: string; cents: number; side?: string }[], invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_splits", { id, parts });
}
/** As setSplits; with `remember`, the merchant's new lines are split the same way (by share). Returns how many other lines were split. */
export async function saveSplit(id: number, parts: { category: string; cents: number; side?: string }[], remember: boolean, invoke?: Invoke): Promise<number> {
  return Number((await (await resolve(invoke))("set_splits", { id, parts, remember })) ?? 0);
}
export type TextMatch = "contains" | "exact" | "startsWith";
export interface RuleConditions {
  merchant?: { how: TextMatch; text: string };
  direction?: "in" | "out";
  /** Sizes in cents, ignoring sign, inclusive. */
  minCents?: number;
  maxCents?: number;
  accounts?: number[];
  owners?: string[];
  /** The line's category now; "" is uncategorized. */
  categories?: string[];
}
export interface RuleActions {
  category?: string;
  rename?: string;
  addTags?: string[];
  hide?: boolean;
  side?: Side;
  /** Shares in hundredths of a percent; they add up to 10000. */
  split?: { category: string; basisPoints: number; side?: Side }[];
  /** Count matching lines (transfers too) toward this goal, by its id. */
  goal?: string;
}
export interface SmartRule {
  /** 0 for a new rule. */
  id: number;
  name: string;
  enabled: boolean;
  when: RuleConditions;
  then: RuleActions;
}
export interface SmartRuleRow extends SmartRule {
  summary: string;
}
export interface RulePreview {
  summary: string;
  matched: number;
  wouldChange: number;
  closed: number;
  lines: { id: number; day: string; payee: string; amountCents: number; account: string; changes: string[] }[];
}
/** Saved smart rules, in the order they run. */
export async function listSmartRules(invoke?: Invoke): Promise<SmartRuleRow[]> {
  return (await (await resolve(invoke))("smart_rules")) as SmartRuleRow[];
}
export async function saveSmartRule(rule: SmartRule, invoke?: Invoke): Promise<SmartRuleRow> {
  return (await (await resolve(invoke))("save_smart_rule", { rule })) as SmartRuleRow;
}
export async function deleteSmartRule(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("delete_smart_rule", { id });
}
export async function moveSmartRule(id: number, up: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("move_smart_rule", { id, up });
}
/** What a rule would change on existing lines; changes nothing. */
export async function previewSmartRule(rule: SmartRule, invoke?: Invoke): Promise<RulePreview> {
  return (await (await resolve(invoke))("preview_smart_rule", { rule })) as RulePreview;
}
/** Apply a saved rule to existing lines (open months). Returns how many changed. */
export async function applySmartRule(id: number, invoke?: Invoke): Promise<number> {
  return Number((await (await resolve(invoke))("apply_smart_rule", { id })) ?? 0);
}
export async function setMerchantName(id: number, name: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_merchant_name", { id, name });
}
export async function setHidden(id: number, hidden: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_hidden", { id, hidden });
}
export async function exportTransactions(from: string, to: string, invoke?: Invoke, side?: Side): Promise<string> {
  return (await (await resolve(invoke))("export_transactions", side ? { from, to, side } : { from, to })) as string;
}
/** An Excel workbook of the same lines, with amounts as numbers. */
export async function exportTransactionsXlsx(from: string, to: string, invoke?: Invoke, side?: Side): Promise<string> {
  return (await (await resolve(invoke))("export_transactions_xlsx", side ? { from, to, side } : { from, to })) as string;
}

/** Save a report, table or data file into the Exports folder; returns where it went. */
export async function saveReport(
  stem: string,
  kind: "html" | "csv" | "json",
  content: string,
  invoke?: Invoke,
): Promise<string> {
  return (await (await resolve(invoke))("save_report", { stem, kind, content })) as string;
}

/** A report laid out as a PDF by the app (PLAT-10). */
export type PdfBlock =
  | { type: "heading" | "paragraph" | "big" | "note"; text: string }
  | { type: "table"; columns: string[]; rows: string[][] };
export interface PdfDoc {
  title: string;
  subtitle?: string;
  blocks: PdfBlock[];
}
/** Save a PDF into the Exports folder; returns where it went. */
export async function savePdf(stem: string, doc: PdfDoc, invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("save_pdf_report", { stem, doc })) as string;
}

export interface BudgetRow {
  category: string;
  budgetCents: number;
  spentCents: number;
  remainingCents: number;
  rolloverCents?: number;
  rolls?: boolean;
}
/** Monthly budget in cents by category; "*" is the overall budget. */
export const TOTAL_BUDGET = "*";
/** Adds `side` to a command's arguments only for one side, so "all" calls look as before. */
function withSide<T extends Record<string, unknown>>(args: T, side?: SideFilter): T & { side?: Side } {
  return side && side !== "all" ? { ...args, side } : args;
}
/** With the business switch on, "business" shows the business's own budgets against business spending. */
export async function budgetStatus(day: string, grain: string, invoke?: Invoke, side?: SideFilter): Promise<BudgetRow[]> {
  return (await (await resolve(invoke))("budget_status", withSide({ day, grain }, side))) as BudgetRow[];
}
export async function setBudgetRollover(category: string, on: boolean, invoke?: Invoke, side?: SideFilter): Promise<void> {
  await (await resolve(invoke))("set_budget_rollover", withSide({ category, on }, side));
}
export interface BudgetFillRow {
  category: string;
  /** Average monthly spending over the months counted, rounded up to a whole dollar. */
  averageCents: number;
  lastMonthCents: number;
  monthsWithSpending: number;
  currentCents: number | null;
}
export interface BudgetFill {
  months: number;
  fromMonth: string | null;
  toMonth: string | null;
  rows: BudgetFillRow[];
  totalAverageCents: number;
}
/** Average monthly spending by category over the last `months` whole months. */
export async function budgetFill(day: string, months: number, invoke?: Invoke, side?: SideFilter): Promise<BudgetFill> {
  return (await (await resolve(invoke))("budget_fill", withSide({ day, months }, side))) as BudgetFill;
}
/** Set several monthly budgets at once; with `total`, the overall budget becomes their sum. */
export async function applyBudgetFill(picks: { category: string; monthlyCents: number }[], total: boolean, invoke?: Invoke, side?: SideFilter): Promise<void> {
  await (await resolve(invoke))("apply_budget_fill", withSide({ picks, total }, side));
}
export type BudgetKind = "fixed" | "flexible" | "nonMonthly";
export interface BudgetGroupRow {
  category: string;
  kind: BudgetKind;
  guessed: boolean;
  budgetCents: number;
  spentCents: number;
  remainingCents: number;
  yearBudgetCents: number;
  yearSpentCents: number;
}
export interface BudgetGroup {
  kind: BudgetKind;
  label: string;
  budgetCents: number;
  spentCents: number;
  remainingCents: number;
  rows: BudgetGroupRow[];
}
/** This month's budgets grouped as fixed, flexible and non-monthly. */
export async function budgetGroups(day: string, invoke?: Invoke, side?: SideFilter): Promise<BudgetGroup[]> {
  return (await (await resolve(invoke))("budget_groups", withSide({ day }, side))) as BudgetGroup[];
}
/** Move a category to a group; "" lets Golden guess again. */
export async function setBudgetKind(category: string, kind: BudgetKind | "", invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_budget_kind", { category, kind });
}
export interface NeedRow {
  category: string;
  annualCents: number;
  need: boolean;
  guessed: boolean;
}
export interface NeedsWants {
  months: number;
  needsCents: number;
  wantsCents: number;
  rows: NeedRow[];
}
/** The last 12 whole months of spending split into needs and wants, per year. */
export async function needsWants(day: string, invoke?: Invoke): Promise<NeedsWants> {
  return (await (await resolve(invoke))("needs_wants", { day })) as NeedsWants;
}
/** Mark a category as a need or a want; null lets Golden guess again. */
export async function setCategoryNeed(category: string, need: boolean | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_category_need", { category, need });
}
export interface AcaEstimate {
  benchmarkCents: number;
  fplPercent: number;
  expectedCents: number;
  creditCents: number;
  netCents: number;
  netPerPersonCents: number;
  cliffCents: number;
  medicaidLikely: boolean;
}
/** 2026 marketplace cover before Medicare: benchmark premium, premium tax credit and net cost. */
export async function acaEstimate(ages: number[], householdSize: number, incomeCents: number, invoke?: Invoke): Promise<AcaEstimate> {
  return (await (await resolve(invoke))("aca_estimate", { ages, householdSize, incomeCents })) as AcaEstimate;
}
export async function setBudget(category: string, monthlyCents: number, invoke?: Invoke, side?: SideFilter): Promise<void> {
  await (await resolve(invoke))("set_budget", withSide({ category, monthlyCents }, side));
}

/**
 * Ask where to save the household workbook (accounts, transactions, mine/yours/ours, budgets,
 * plan and scenarios) and write it there. Returns the saved path, or null if cancelled.
 */
export async function exportHouseholdWorkbook(from: string, to: string, invoke?: Invoke): Promise<string | null> {
  return ((await (await resolve(invoke))("export_household_workbook", { from, to })) ?? null) as string | null;
}
export async function exportBackup(invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("export_backup")) as string;
}

export interface RestoreReport {
  accounts: number;
  added: number;
  skippedDuplicates: number;
  skippedClosed: number;
  settingsRestored: string[];
  /** Vault documents added (ones already here are left alone). */
  documentsRestored?: number;
  /** People in the backup with no one here to match; what they owned came back as joint. */
  unmatchedPeople?: string[];
}
export async function restoreBackup(bytes: Uint8Array, invoke?: Invoke): Promise<RestoreReport> {
  return (await (await resolve(invoke))("restore_backup", { bytes: Array.from(bytes) })) as RestoreReport;
}

export interface Pricing {
  currency: string;
  coreCents: number;
  plaidCents: number;
  plaidInterval: "month" | "year";
  plaidYearlyCents: number;
  corePriceId: string | null;
  plaidPriceId: string | null;
  coreCheckoutUrl: string | null;
  plaidCheckoutUrl: string | null;
  warning: string | null;
}
/** Shown until the app answers (and in a plain browser). Must match crates/fin-license/data/pricing.json. */
export const DEFAULT_PRICING: Pricing = {
  currency: "USD",
  coreCents: 3999,
  plaidCents: 997,
  plaidInterval: "month",
  plaidYearlyCents: 9997,
  corePriceId: null,
  plaidPriceId: null,
  coreCheckoutUrl: null,
  plaidCheckoutUrl: null,
  warning: null,
};
export async function getPricing(invoke?: Invoke): Promise<Pricing> {
  try {
    const p = (await (await resolve(invoke))("pricing")) as Pricing;
    return typeof p?.coreCents === "number" && typeof p?.plaidCents === "number" ? p : DEFAULT_PRICING;
  } catch {
    return DEFAULT_PRICING;
  }
}

export async function setLibraryFolder(path: string, invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("set_library_folder", { path })) as string;
}

export async function openCheckout(plan: "core" | "plaid", invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("open_checkout", { plan });
}

export interface ForecastMonth {
  month: string;
  incomeCents: number;
  spendingCents: number;
  netCents: number;
  balanceCents: number;
}
export interface Forecast {
  startBalanceCents: number;
  historyMonths: number;
  seasonalIncome: boolean;
  months: ForecastMonth[];
}
export async function getForecast(months: number, invoke?: Invoke): Promise<Forecast> {
  return (await (await resolve(invoke))("forecast", { months })) as Forecast;
}

export interface SheetLine {
  name: string;
  kind: string;
  cents: number;
}
export interface BalanceSheet {
  assets: SheetLine[];
  debts: SheetLine[];
  assetsCents: number;
  debtsCents: number;
  netWorthCents: number;
  /** Subtotals per account group; empty when no account is in a group. */
  groups?: GroupTotal[];
}
export interface GroupTotal {
  name: string;
  assetsCents: number;
  debtsCents: number;
  netCents: number;
  accounts: string[];
}
export async function setAccountGroup(accountId: number, group: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_account_group", { accountId, group });
}
export const HOLDING_KINDS = ["Vehicle", "Crypto", "Private stock", "Collectible", "Precious metals", "Property", "Other asset"] as const;
export async function addHolding(name: string, kind: string, valueCents: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("add_holding", { name, kind, valueCents });
}
/** Hand-entered accounts that hold money, by the label they are added with. */
export const ACCOUNT_KINDS = ["Checking", "Savings", "Cash", "Brokerage", "Retirement", "HSA", "529 college savings"] as const;
/** Kinds of debt Add a debt offers. */
export const DEBT_KINDS = ["Mortgage", "Auto loan", "Student loan", "Credit card", "Personal loan", "HELOC", "Medical debt", "Family loan", "Other debt"] as const;
/** Add an account at its balance now; it counts on Net worth straight away. Returns its id. */
export async function addManualAccount(name: string, kind: string, balanceCents: number, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("add_manual_account", { name, kind, balanceCents })) as number;
}
export interface NewDebt {
  name: string;
  kind: string;
  owedCents: number;
  /** Yearly rate in hundredths of a percent: 650 is 6.5%. */
  aprBp: number;
  /** Monthly payment; 0 with a term works it out. */
  paymentCents: number;
  termMonths: number | null;
}
/** Add a debt with its rate, payment and term; it shows on Net worth and Loans. Returns its id. */
export async function addDebt(debt: NewDebt, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("add_debt", { debt })) as number;
}
/** An adjustable rate: fixed for a while, then reset every so often. Rates in hundredths of a percent. */
export interface Arm {
  fixedMonths: number;
  adjustEveryMonths: number;
  expectedBp: number;
  firstCapBp: number;
  periodicCapBp: number;
  lifetimeCapBp: number;
}
/** What was typed about a mortgage; blanks are worked out. Money is monthly cents. */
export interface MortgageDetails {
  originalCents: number | null;
  /** YYYY-MM of the first payment. */
  firstPayment: string | null;
  termMonths: number | null;
  aprBp: number | null;
  /** Principal and interest a month. */
  paymentCents: number | null;
  monthsLeft: number | null;
  propertyTaxCents: number;
  insuranceCents: number;
  escrowed: boolean;
  homeAccountId: number | null;
  pmiCents: number;
  pmiUntil: string | null;
  homePriceCents: number | null;
  arm: Arm | null;
  extraCents: number;
  skipDeduction: boolean;
}
export const emptyMortgage = (): MortgageDetails => ({
  originalCents: null,
  firstPayment: null,
  termMonths: null,
  aprBp: null,
  paymentCents: null,
  monthsLeft: null,
  propertyTaxCents: 0,
  insuranceCents: 0,
  escrowed: true,
  homeAccountId: null,
  pmiCents: 0,
  pmiUntil: null,
  homePriceCents: null,
  arm: null,
  extraCents: 0,
  skipDeduction: false,
});
export interface MortgageSummary {
  balanceCents: number;
  aprBp: number;
  paymentCents: number;
  monthsLeft: number;
  /** Which of "balance", "rate", "payment", "months left" were worked out. */
  workedOut: string[];
  paymentsMade: number;
  escrowCents: number;
  pmiCents: number;
  extraCents: number;
  totalPaymentCents: number;
  payoffMonth: string | null;
  interestLeftCents: number;
  monthsSaved: number;
  interestSavedCents: number;
  /** YYYY-MM of the last PMI payment. */
  pmiEnds: string | null;
  scheduledBalanceCents: number | null;
  homeValueCents: number | null;
  equityCents: number | null;
  ltvBp: number | null;
  nextReset: string | null;
  paymentAfterResetCents: number | null;
  worstPaymentCents: number | null;
  yearInterestCents: number;
  yearDeductibleCents: number;
  notes: string[];
  complete: boolean;
}
export interface NewMortgage {
  name: string;
  owedCents: number | null;
  details: MortgageDetails;
  /** A home value to add as a new property when no home was picked. */
  newHomeCents: number | null;
}
export interface MortgageTax {
  mortgages: number;
  interestCents: number;
  deductibleInterestCents: number;
  pmiCents: number;
  propertyTaxCents: number;
}
export async function addMortgage(mortgage: NewMortgage, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("add_mortgage", { mortgage })) as number;
}
export async function getMortgageDetails(accountId: number, invoke?: Invoke): Promise<MortgageDetails> {
  return (await (await resolve(invoke))("mortgage_details", { accountId })) as MortgageDetails;
}
export async function getMortgageSummary(accountId: number, invoke?: Invoke): Promise<MortgageSummary> {
  return (await (await resolve(invoke))("mortgage_summary", { accountId })) as MortgageSummary;
}
export async function previewMortgage(details: MortgageDetails, owedCents: number | null, homeValueCents: number | null, invoke?: Invoke): Promise<MortgageSummary> {
  return (await (await resolve(invoke))("preview_mortgage", { details, owedCents, homeValueCents })) as MortgageSummary;
}
/** Save a mortgage's details as they are edited; returns what is worked out from them. */
export async function setMortgage(accountId: number, details: MortgageDetails, owedCents: number | null, invoke?: Invoke): Promise<MortgageSummary> {
  return (await (await resolve(invoke))("set_mortgage", { accountId, details, owedCents })) as MortgageSummary;
}
/** Homes a mortgage can be linked to: [account id, name, value in cents]. */
export async function getMortgageHomes(invoke?: Invoke): Promise<[number, string, number][]> {
  return (await (await resolve(invoke))("mortgage_homes", {})) as [number, string, number][];
}
export interface StatementFill {
  name: string;
  owedCents: number | null;
  details: MortgageDetails;
  found: string[];
  notes: string[];
}
/** Read a mortgage statement (PDF, scan or photo) into the form's fields; nothing is saved. */
export async function readMortgageStatement(bytes: Uint8Array, invoke?: Invoke): Promise<StatementFill> {
  return (await (await resolve(invoke))("read_mortgage_statement", { bytes: Array.from(bytes) })) as StatementFill;
}
export async function getMortgageTaxYear(invoke?: Invoke): Promise<MortgageTax> {
  return (await (await resolve(invoke))("mortgage_tax_year", {})) as MortgageTax;
}
export const ESTIMATE_KINDS = ["Property", "Vehicle", "Collectible", "Precious metals", "Other asset"] as const;
export interface ValueEstimate {
  lowCents: number;
  likelyCents: number;
  highCents: number;
  basis: string;
}
/** A rough AI value from a short description; nothing is saved. */
export async function estimateValue(kind: string, description: string, invoke?: Invoke): Promise<ValueEstimate> {
  return (await (await resolve(invoke))("estimate_value", { kind, description })) as ValueEstimate;
}
export async function getBalanceSheet(invoke?: Invoke): Promise<BalanceSheet> {
  return (await (await resolve(invoke))("balance_sheet")) as BalanceSheet;
}

export interface PaystubSummary {
  employer: string;
  payDate: string | null;
  frequency: string;
  periodsPerYear: number;
  grossCents: number;
  netCents: number;
  federalTaxCents: number;
  stateTaxCents: number;
  socialSecurityCents: number;
  medicareCents: number;
  retirementCents: number;
  benefitsCents: number;
  annualGrossCents: number;
  annualRetirementCents: number;
  incomeTaxRateBp: number;
}
export async function readPaystub(text: string, invoke?: Invoke): Promise<PaystubSummary> {
  return (await (await resolve(invoke))("read_paystub", { text })) as PaystubSummary;
}
export async function applyPaystub(text: string, person: number, invoke?: Invoke): Promise<StreamRow> {
  return (await (await resolve(invoke))("apply_paystub", { text, person })) as StreamRow;
}

export interface AllocationStep {
  name: string;
  cents: number;
  why: string;
}
export interface Allocation {
  yearlySavingsCents: number;
  steps: AllocationStep[];
}
export async function suggestAllocation(yearlySavingsCents: number, invoke?: Invoke): Promise<Allocation> {
  return (await (await resolve(invoke))("suggest_allocation", { yearlySavingsCents })) as Allocation;
}

export async function setOpeningBalance(accountId: number, cents: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_opening_balance", { accountId, cents });
}

/** Whether an account's CSV files print charges as positive amounts (null: detect per file). */
export async function setAmountsReversed(accountId: number, reversed: boolean | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_amounts_reversed", { accountId, reversed });
}

export interface Recurring {
  payee: string;
  cadence: string;
  typicalCents: number;
  timesSeen: number;
  lastSeen: string;
  nextExpected: string;
  yearlyCents: number;
  /** The side its latest line counts on. */
  side?: Side;
  /** The category of its latest line, when it has one. */
  category?: string;
  /** The account its latest line is in, and that account's kind. */
  account?: string;
  accountKind?: string;
  /** Money in that lands in checking or savings, and that the person hasn't said isn't pay. */
  pay?: boolean;
}
/** One line behind a setup figure, with where it came from. */
export interface LineSource {
  id: number;
  day: string;
  account: string;
  accountKind: string;
  /** The description as the statement or bank printed it. */
  payee: string;
  memo: string;
  cents: number;
  category?: string;
  /** The statement in Documents that prints this line. */
  statement?: { id: number; name: string };
}
export async function getRecurringLines(payee: string, moneyIn: boolean, from: string, to: string, invoke?: Invoke): Promise<LineSource[]> {
  return (await (await resolve(invoke))("recurring_lines", { payee, moneyIn, from, to })) as LineSource[];
}
export async function getLineSources(ids: number[], invoke?: Invoke): Promise<LineSource[]> {
  return (await (await resolve(invoke))("line_sources", { ids })) as LineSource[];
}
/** Give these lines one category and learn their merchants. Returns how many changed. */
export async function setLinesCategory(ids: number[], category: string, invoke?: Invoke): Promise<number> {
  return Number((await (await resolve(invoke))("set_lines_category", { ids, category })) ?? 0);
}
export async function setNotPay(payee: string, notPay: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_not_pay", { payee, notPay });
}
export async function vaultOpen(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("vault_open", { id });
}
export interface WatchList {
  name: string;
  query: string;
}
export async function getWatchLists(invoke?: Invoke): Promise<WatchList[]> {
  return (await (await resolve(invoke))("watch_lists")) as WatchList[];
}
export async function saveWatchLists(lists: WatchList[], invoke?: Invoke): Promise<WatchList[]> {
  return (await (await resolve(invoke))("save_watch_lists", { lists })) as WatchList[];
}
export async function getCancelMarks(invoke?: Invoke): Promise<string[]> {
  return (await (await resolve(invoke))("cancel_marks")) as string[];
}
export async function setCancelMark(payee: string, on: boolean, invoke?: Invoke): Promise<string[]> {
  return (await (await resolve(invoke))("set_cancel_mark", { payee, on })) as string[];
}
export async function getRecurring(from: string, to: string, invoke?: Invoke): Promise<Recurring[]> {
  return (await (await resolve(invoke))("recurring", { from, to })) as Recurring[];
}

export interface DebtRow {
  name: string;
  balanceCents: number;
  aprBp: number;
  minCents: number;
  termMonths?: number | null;
  hasTerms: boolean;
  /** A loan Golden made from payments on a statement: what it needs. */
  needs?: string | null;
  /** Payments seen toward it, while its balance is unknown. */
  payments?: PaymentsSeen | null;
}
export interface PaidOff {
  name: string;
  month: number;
}
export interface Payoff {
  feasible: boolean;
  months: number;
  totalInterestCents: number;
  totalPaidCents: number;
  order: PaidOff[];
}
export interface DebtPlan {
  debts: DebtRow[];
  extraCents: number;
  avalanche: Payoff | null;
  snowball: Payoff | null;
  minimumsOnly: Payoff | null;
}
export async function getDebtPlan(extraCents: number, invoke?: Invoke): Promise<DebtPlan> {
  return (await (await resolve(invoke))("debt_plan", { extraCents })) as DebtPlan;
}
export type CareKind = "nursing_home_private" | "nursing_home_semi_private" | "assisted_living" | "adult_day" | "caregiver";
export interface CareCost {
  annualCents: number;
  national: boolean;
}
export async function getCareCost(state: string, kind: CareKind, invoke?: Invoke): Promise<CareCost> {
  return (await (await resolve(invoke))("care_cost", { state, kind })) as CareCost;
}

export interface OffsetEffect {
  monthsWithout: number;
  monthsWith: number;
  interestWithoutCents: number;
  interestWithCents: number;
  interestSavedCents: number;
}
export async function getMortgageOffset(
  balanceCents: number,
  rateBp: number,
  yearsLeft: number,
  offsetCents: number,
  invoke?: Invoke,
): Promise<OffsetEffect> {
  return (await (await resolve(invoke))("mortgage_offset", { balanceCents, rateBp, yearsLeft, offsetCents })) as OffsetEffect;
}
export async function setDebtTerms(name: string, aprBp: number, minCents: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_debt_terms", { name, aprBp, minCents });
}

export interface Insight {
  kind: string;
  text: string;
}
export async function getInsights(invoke?: Invoke): Promise<Insight[]> {
  return (await (await resolve(invoke))("insights")) as Insight[];
}

export interface GoalLink {
  accountId: number;
  /** A set amount; left out for the whole balance. */
  cents?: number;
}
export interface Goal {
  /** Stable id the engine gives the item, so alternate plans can name it. */
  id?: string;
  name: string;
  /** Save up: the amount to reach. Pay down: how much of the debt to pay off (0 = all of it). */
  targetCents: number;
  savedCents: number;
  /** YYYY-MM-DD, or "" for no target date. */
  byDate: string;
  /** Accounts whose balance fills the goal; then savedCents is worked out from them. A pay-down goal has one: the debt. */
  links?: GoalLink[];
  /** "save" (default) or "pay_down". */
  kind?: GoalKind;
  /** A built-in picture name, or a small data: URL the person picked. */
  image?: string;
  /** Planned each month. */
  monthlyCents?: number | null;
  /** Off: money taken out of linked accounts after the goal began still counts. Default on. */
  spendingReduces?: boolean;
  startCents?: number | null;
  started?: string;
}
export type GoalKind = "save" | "pay_down";
export type GoalStatus = "done" | "ahead" | "on_track" | "behind" | "past_due" | "no_date" | "unknown";
export interface GoalRow extends Goal {
  kind: GoalKind;
  image: string;
  monthsLeft: number;
  monthlyNeededCents: number;
  percent: number;
  /** Can pass 100 once a goal is overshot. */
  percentRaw?: number;
  status: GoalStatus;
  typicalMonthlyCents: number | null;
  linkedAccounts?: string[];
  paceCents?: number | null;
  paceFrom?: "planned" | "minimum" | "typical" | null;
  /** YYYY-MM at the current pace. */
  projected?: string | null;
  /** Months ahead of the date (negative: late). */
  monthsAhead?: number | null;
  spendingReduces: boolean;
  owedCents?: number | null;
  /** What lines linked by a rule add, and how many there are. */
  ruleCents?: number;
  ruleLines?: number;
}
export async function getGoals(invoke?: Invoke): Promise<GoalRow[]> {
  return (await (await resolve(invoke))("goals")) as GoalRow[];
}
export async function setGoal(goal: Goal, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_goal", { goal });
}
export async function removeGoal(name: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("remove_goal", { name });
}

export type PayMode = "planned" | "avalanche" | "snowball";
export interface PayDownDebt {
  /** 0 for an example debt. */
  accountId: number;
  name: string;
  group: string;
  balanceCents: number;
  aprBp: number;
  paymentCents: number;
  /** The rate and payment are typical figures, not the person's own. */
  assumed: boolean;
  excluded: boolean;
  /** YYYY-MM it reaches zero. */
  paidOff: string | null;
  goal: string | null;
  image: string;
  byDate: string;
  /** What was owed when paying it down began; with the balance, gives the share paid. */
  startCents?: number;
}
export interface PayDownWay {
  mode: PayMode;
  feasible: boolean;
  months: number;
  debtFree: string | null;
  interestCents: number;
  totalCents: number;
}
export interface PayDownPoint {
  month: string;
  balances: number[];
  interestCents: number;
  principalCents: number;
}
export interface PayDown {
  example: boolean;
  debts: PayDownDebt[];
  included: string[];
  principalCents: number;
  mode: PayMode;
  extraCents: number;
  ways: PayDownWay[];
  timeline: PayDownPoint[];
}
export interface PayDownSettings {
  excluded: number[];
  mode: PayMode;
  extraCents: number;
}
/** Every debt and how it clears; mode and extra try another way without saving it. */
export async function getPayDown(mode?: PayMode, extraCents?: number, invoke?: Invoke): Promise<PayDown> {
  return (await (await resolve(invoke))("pay_down", { mode: mode ?? null, extraCents: extraCents ?? null })) as PayDown;
}
export async function setPayDownSettings(settings: PayDownSettings, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_pay_down_settings", { settings });
}

export interface NetWorthPoint {
  month: string;
  netWorthCents: number;
  /** The person recorded this month themselves. */
  recorded?: boolean;
}
export interface ProgressPoint {
  month: string;
  actualChangeCents: number;
  projectedChangeCents: number;
}
export interface ProgressReport {
  started: string;
  points: ProgressPoint[];
  aheadCents: number;
  journal?: JournalPoint[];
}
export interface JournalPoint {
  date: string;
  note: string;
  savingsCents: number;
  projectedCents: number;
  aheadCents: number;
}
export async function addJournalEntry(date: string, savingsCents: number, note: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("add_journal_entry", { date, savingsCents, note });
}
export async function removeJournalEntry(date: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("remove_journal_entry", { date });
}
export async function getProgress(invoke?: Invoke): Promise<ProgressReport | null> {
  const r = (await (await resolve(invoke))("progress")) as ProgressReport | null;
  return r && Array.isArray(r.points) ? r : null;
}
export async function startProgress(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("start_progress");
}
export async function stopProgress(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("stop_progress");
}

export interface NetWorthPeriod {
  /** "2026-11", "2026-Q4", "2026-W47" or "2026". */
  period: string;
  /** The day balances are taken: the period's last day, or today. */
  end: string;
  /** Held at the end, per `assetClasses`. */
  assets: number[];
  /** Owed at the end, per `debtClasses`, as positive amounts. */
  debts: number[];
  assetsCents: number;
  debtsCents: number;
  netWorthCents: number;
  changeCents: number;
  incomeCents: number;
  spendingCents: number;
}
export interface AccountSeries {
  id: number;
  name: string;
  kind: string;
  owed: boolean;
  /** Index into `debtClasses` when owed, else `assetClasses`. */
  class: number;
  /** Signed balance at the end of each period. */
  values: number[];
}
export interface NetWorthSeries {
  grain: string;
  assetClasses: string[];
  debtClasses: string[];
  periods: NetWorthPeriod[];
  accounts: AccountSeries[];
  firstDay: string | null;
  owners: OwnerChoice[];
  business: boolean;
}
/** Net worth by kind with income and spending per period; `periods` 0 means since the first line. */
export async function getNetWorthSeries(
  grain: string,
  periods: number,
  owner: string | null,
  side: SideFilter,
  invoke?: Invoke,
): Promise<NetWorthSeries> {
  return (await (await resolve(invoke))("net_worth_series", {
    grain,
    periods,
    owner: owner && owner !== "all" ? owner : null,
    side: side === "all" ? null : side,
  })) as NetWorthSeries;
}

export async function getNetWorthHistory(months: number, invoke?: Invoke): Promise<NetWorthPoint[]> {
  return (await (await resolve(invoke))("net_worth_history", { months })) as NetWorthPoint[];
}

export interface Gap {
  estimatedCents: number;
  withheldCents: number;
  differenceCents: number;
}
export interface WithholdingCheck {
  taxableWagesCents: number;
  federal: Gap;
  state: Gap;
  missing: string[];
  stateIsEstimate: boolean;
}
export async function getWithholdingCheck(invoke?: Invoke): Promise<WithholdingCheck> {
  return (await (await resolve(invoke))("withholding_check")) as WithholdingCheck;
}

export interface AppInfo {
  name: string;
  version: string;
  /** The CI build number, or "dev" for a local build. */
  build: string;
  commit: string;
  mode: string;
}
export async function appInfo(invoke?: Invoke): Promise<AppInfo> {
  return (await (await resolve(invoke))("app_info")) as AppInfo;
}

export interface ModelSettings {
  endpoint: string;
  name: string;
}
export async function modelSettings(invoke?: Invoke): Promise<ModelSettings> {
  return (await (await resolve(invoke))("model_settings")) as ModelSettings;
}
export async function setModel(endpoint: string, name: string, invoke?: Invoke): Promise<ModelSettings> {
  return (await (await resolve(invoke))("set_model", { endpoint, name })) as ModelSettings;
}

export interface SetupStep {
  key: string;
  title: string;
  done: boolean;
  /** Sidebar page that does it. */
  page: string;
}
export interface Setup {
  steps: SetupStep[];
  done: number;
  complete: boolean;
}
export async function setupProgress(invoke?: Invoke): Promise<Setup> {
  return (await (await resolve(invoke))("setup_progress")) as Setup;
}

/** A section of staged setup. status: found (seen in the data), open, none, later or done. */
export interface OnboardingSection {
  key: string;
  stage: number;
  title: string;
  detail: string;
  status: "found" | "open" | "none" | "later" | "done";
  found: boolean;
  /** Sidebar name of the screen that does it, or "Settings > Family". */
  page: string;
  action: string;
}
export interface OnboardingStage {
  n: number;
  title: string;
  blurb: string;
  sections: OnboardingSection[];
  canFinish: boolean;
  whyNot: string | null;
}
export interface Onboarding {
  /** 1 to 3 while setting up, 4 once setup is finished. */
  stage: number;
  stages: OnboardingStage[];
  later: OnboardingSection[];
  /** Whose pay each paycheck is, by payee. */
  payNames: Record<string, string>;
  /** Pay added in the pay step (paystubs, by hand, picked from deposits). */
  paySources?: PaySource[];
  /** Set up Golden shows in the sidebar: until setup is finished with nothing left, or "I'm done with setup". */
  inSidebar?: boolean;
}
export const SETUP_DONE = 4;
export async function onboarding(invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("onboarding")) as Onboarding;
}
/** Answer a section: "none", "later" or "done"; null takes the answer back. */
export async function setOnboardingAnswer(key: string, answer: "none" | "later" | "done" | null, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("set_onboarding_answer", { key, answer })) as Onboarding;
}
export async function finishOnboardingStage(stage: number, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("finish_onboarding_stage", { stage })) as Onboarding;
}
export async function setOnboardingPayName(payee: string, name: string | null, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("set_onboarding_pay_name", { payee, name })) as Onboarding;
}
/** "I'm done with setup" (true) takes Set up Golden out of the sidebar; false brings it back. */
export async function hideOnboarding(hidden: boolean, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("hide_onboarding", { hidden })) as Onboarding;
}
/** Pay added in setup's pay step, per paycheck. */
export interface PaySource {
  id: string;
  label: string;
  whose: string;
  /** weekly, biweekly, semimonthly, monthly, yearly or irregular (then amounts are per month). */
  cadence: string;
  netCents: number;
  grossCents: number;
  retirementCents: number;
  source: "paystub" | "hand" | "deposits";
  documentId?: number | null;
  payDate?: string | null;
  /** From a paystub: Gross pay, then each tax and deduction (negative), in Golden's categories. They add up to net pay. */
  lines?: { category: string; cents: number }[];
}
export async function backOnboardingStage(stage: number, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("back_onboarding_stage", { stage })) as Onboarding;
}
export async function savePaySource(source: PaySource, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("save_pay_source", { source })) as Onboarding;
}
export async function removePaySource(id: string, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("remove_pay_source", { id })) as Onboarding;
}
export async function addPaystub(name: string, bytes: Uint8Array, invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("add_paystub", { name, bytes: Array.from(bytes) })) as Onboarding;
}
export async function skipOnboarding(invoke?: Invoke): Promise<Onboarding> {
  return (await (await resolve(invoke))("skip_onboarding")) as Onboarding;
}

export interface ModelStatus {
  ramGb: number;
  id: string;
  name: string;
  sizeMb: number;
  installed: boolean;
  path: string;
}
export interface ModelProgress {
  running: boolean;
  downloadedMb: number;
  totalMb: number;
  error: string;
}
export async function modelStatus(invoke?: Invoke): Promise<ModelStatus> {
  return (await (await resolve(invoke))("model_status")) as ModelStatus;
}
export async function startModelDownload(id: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("start_model_download", { id });
}
export async function modelProgress(invoke?: Invoke): Promise<ModelProgress> {
  return (await (await resolve(invoke))("model_progress")) as ModelProgress;
}
/** Stop the model download. `discard` deletes the unfinished file; without it the download is
 * paused and the next start resumes. */
export async function cancelModelDownload(invoke?: Invoke, discard = false): Promise<void> {
  await (await resolve(invoke))("cancel_model_download", { discard });
}
export async function removeModel(id: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("remove_model", { id });
}

export interface CategorySuggestion {
  id: number;
  payee: string;
  category: string;
}
export async function suggestCategories(invoke?: Invoke): Promise<CategorySuggestion[]> {
  return (await (await resolve(invoke))("suggest_categories")) as CategorySuggestion[];
}

export interface ExplainFacts {
  successRate: number;
  depletedYear: number | null;
  retireAge: number | null;
  horizonAge: number | null;
  compare: { beforeRate: number; afterRate: number; change: string } | null;
}
export interface Explanation {
  text: string;
  /** "model" or "built-in". */
  source: string;
}
export async function explainResult(facts: ExplainFacts, invoke?: Invoke): Promise<Explanation> {
  return (await (await resolve(invoke))("explain_result", { facts })) as Explanation;
}

export interface AssumptionSuggestion {
  key: string;
  label: string;
  reason: string;
  /** "model" or "built-in". */
  source: string;
}
export async function suggestAssumptions(invoke?: Invoke): Promise<AssumptionSuggestion[]> {
  return (await (await resolve(invoke))("suggest_assumptions")) as AssumptionSuggestion[];
}

export interface AiActivityEntry {
  at: string;
  task: string;
  ok: boolean;
  millis: number;
  promptChars: number;
  replyChars: number;
  /** "local" (this computer) or "cloud" (Turtle AI). */
  engine?: string;
  /** Turtle AI credits a cloud run cost. */
  credits?: number | null;
  error: string | null;
}
export async function aiActivity(invoke?: Invoke): Promise<AiActivityEntry[]> {
  return (await (await resolve(invoke))("ai_activity")) as AiActivityEntry[];
}
export async function clearAiActivity(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("clear_ai_activity");
}

/** One AI call in the usage log: metadata only, never the prompt or the answer. */
export interface AiCall {
  /** Local time, "YYYY-MM-DD HH:MM:SS". */
  at: string;
  feature: string;
  task: string;
  /** "local" or "cloud". */
  engine: string;
  provider: string;
  model: string;
  inputTokens: number;
  outputTokens: number;
  /** Counted from text length rather than reported by the model. */
  tokensEstimated: boolean;
  millis: number;
  ok: boolean;
  errorCode: string | null;
  /** Estimated cost in millionths of a dollar (cloud only). */
  costMicros: number | null;
  credits: number | null;
}
export interface AiTotals {
  /** Day (YYYY-MM-DD), month (YYYY-MM), feature or model. */
  key: string;
  engine: string;
  calls: number;
  failed: number;
  inputTokens: number;
  outputTokens: number;
  millis: number;
  costMicros: number;
  credits: number;
  estimated: boolean;
}
export interface UsageSummary {
  calls: number;
  failed: number;
  localCalls: number;
  cloudCalls: number;
  inputTokens: number;
  outputTokens: number;
  localTokens: number;
  cloudTokens: number;
  millis: number;
  costMicros: number;
  credits: number;
  estimated: boolean;
}
export interface AiUsage {
  from: string;
  to: string;
  /** "local", "cloud", "off", or "" before AI is set up. */
  aiMode: string;
  privateMode: boolean;
  total: UsageSummary;
  byDay: AiTotals[];
  byMonth: AiTotals[];
  byFeature: AiTotals[];
  byModel: AiTotals[];
  recent: AiCall[];
  firstDay: string | null;
}
export async function aiUsage(days: number, invoke?: Invoke): Promise<AiUsage> {
  return (await (await resolve(invoke))("ai_usage", { days })) as AiUsage;
}
export async function clearAiUsage(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("clear_ai_usage");
}

export interface Connection {
  name: string;
  host: string;
  sends: string;
  inUse: boolean;
  when: string;
}
export interface Connections {
  private: boolean;
  items: Connection[];
}
export async function connections(invoke?: Invoke): Promise<Connections> {
  return (await (await resolve(invoke))("connections")) as Connections;
}
export async function eraseAllData(confirm: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("erase_all_data", { confirm });
}

export interface FolderReport {
  found: number;
  alreadyImported: number;
  imported: ImportReport[];
  failed: { name: string; error: string }[];
}
export async function importFolder(path: string, account: string, kind: string, invoke?: Invoke): Promise<FolderReport> {
  return (await (await resolve(invoke))("import_folder", { path, account, kind })) as FolderReport;
}

export interface Watch {
  path: string;
  account: string;
  kind: string;
}
export async function watchedFolder(invoke?: Invoke): Promise<Watch | null> {
  const w = (await (await resolve(invoke))("watched_folder")) as Watch | null;
  return w && typeof w.path === "string" ? w : null;
}
export async function watchFolder(path: string, account: string, kind: string, invoke?: Invoke): Promise<Watch> {
  return (await (await resolve(invoke))("watch_folder", { path, account, kind })) as Watch;
}
export async function stopWatching(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("stop_watching");
}

/** A folder Golden watches, such as Downloads. */
export interface WatchedFolder {
  path: string;
  /** "copy" leaves the original where it is; "move" takes it out once it is filed. */
  mode: "copy" | "move";
  /** Only bills, statements, tax forms, paystubs and receipts. */
  onlyFinancial: boolean;
  paused: boolean;
  /** Account for CSV files ("" leaves CSV files alone). */
  account: string;
  kind: string;
  lastScan: string | null;
  lastFiled: number;
}
export interface WatchScan {
  path: string;
  filed: FiledDoc[];
  failed: [string, string][];
  more: boolean;
}
export async function watchedFolders(invoke?: Invoke): Promise<WatchedFolder[]> {
  const list = await (await resolve(invoke))("watched_folders");
  return Array.isArray(list) ? (list as WatchedFolder[]) : [];
}
export async function addWatchedFolder(path: string, mode: "copy" | "move", onlyFinancial: boolean, invoke?: Invoke): Promise<WatchedFolder[]> {
  return (await (await resolve(invoke))("add_watched_folder", { path, mode, onlyFinancial })) as WatchedFolder[];
}
export async function updateWatchedFolder(folder: WatchedFolder, invoke?: Invoke): Promise<WatchedFolder[]> {
  return (await (await resolve(invoke))("update_watched_folder", { folder })) as WatchedFolder[];
}
export async function removeWatchedFolder(path: string, invoke?: Invoke): Promise<WatchedFolder[]> {
  return (await (await resolve(invoke))("remove_watched_folder", { path })) as WatchedFolder[];
}
export async function scanWatchedFolders(invoke?: Invoke): Promise<WatchScan[]> {
  return (await (await resolve(invoke))("scan_watched_folders")) as WatchScan[];
}
/** Ask for a folder with the system's folder picker: one to watch, or ("golden") the Golden folder. Null when cancelled. */
export async function chooseFolder(purpose: "watch" | "golden", invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("choose_watch_folder", { purpose })) as string | null;
}
/** The person's Downloads folder, to suggest watching it. */
export async function downloadsFolder(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("downloads_folder")) as string | null;
}

/** One thing filed or imported lately, and where it came from. */
export interface FilingEntry {
  at: string;
  /** "Inbox", a watched folder's name ("Downloads"), "Added", "Camera" or "Scanner". */
  source: string;
  original: string;
  name: string;
  kind: string;
  filedAs: string | null;
  account: string | null;
  added: number;
  already: number;
  duplicate: boolean;
  note: string | null;
  error: string | null;
  /** The full path of the filed file on this computer. */
  path?: string | null;
  /** For one document cut out of a longer file: that file's name and how many it made. */
  splitFrom?: string | null;
  splitCount?: number | null;
  /** "pages 15-21 of 54". */
  pages?: string | null;
  /** What an investment statement changed. */
  changes?: StatementChanges | null;
}
/** What one investment statement did to one account. */
export interface AccountChange {
  accountId: number;
  name: string;
  /** "Roth IRA", "Brokerage"... */
  kind: string;
  last4: string;
  created: boolean;
  owner: string | null;
  valueCents: number | null;
  valueDay: string | null;
  holdings: number;
  read: number;
  added: number;
  duplicates: number;
  problem: string | null;
}
/** Someone a statement names who isn't in Settings > Family yet. */
export interface PersonSuggestion {
  name: string;
  /** "owner", "joint owner", "beneficiary" or "child". */
  role: string;
  accounts: string[];
}
/** Everything one investment statement changed, with the id to undo it. */
export interface StatementChanges {
  id: string;
  institution: string;
  periodEnd: string | null;
  accounts: AccountChange[];
  people: PersonSuggestion[];
  undone?: boolean;
}
/** Undo an investment statement's import. False when there was nothing left to undo. */
/** All accounts: every account with where its figures come from (see fin_app::account_review). */
export interface ReviewSource {
  documentId: number;
  name: string;
  day: string | null;
  valueCents: number | null;
}
export interface ReviewAccount {
  id: number;
  name: string;
  kind: string;
  kindLabel: string | null;
  institution: string | null;
  last4: string | null;
  owner: string;
  balanceCents: number;
  asOf: string | null;
  source: ReviewSource | null;
  statements: number;
  needs: string | null;
  payments?: PaymentsSeen | null;
}
/** Payments seen toward a debt Golden has no statement for yet. */
export interface PaymentsSeen {
  typicalCents: number;
  cadence: string;
  count: number;
  lastDay: string;
}
export interface UnreadDoc {
  documentId: number;
  name: string;
  added: string;
  reason: string;
}
export interface AccountsReview {
  accounts: ReviewAccount[];
  unread: UnreadDoc[];
  assetsCents: number;
  debtsCents: number;
  missingAccounts: number;
}
export interface RereadReport {
  statements: number;
  accountsCreated: number;
  valuesSet: number;
  linesAdded: number;
}
export async function accountsReview(invoke?: Invoke): Promise<AccountsReview> {
  return (await (await resolve(invoke))("accounts_review")) as AccountsReview;
}
export async function rereadStatements(invoke?: Invoke): Promise<RereadReport> {
  return (await (await resolve(invoke))("reread_statements")) as RereadReport;
}
export async function undoStatementImport(id: string, invoke?: Invoke): Promise<boolean> {
  return (await (await resolve(invoke))("undo_statement_import", { id })) as boolean;
}
/** What the person entered on "Fix details"; empty keeps what was read. */
export interface DocFix {
  company?: string;
  last4?: string;
  /** YYYY-MM-DD. */
  date?: string;
}
/** File a document again under corrected details. Returns its updated Recent filing entry. */
export async function fixFiledDocument(filedAs: string, fix: DocFix, invoke?: Invoke): Promise<FilingEntry> {
  return (await (await resolve(invoke))("fix_filed_document", { filedAs, fix })) as FilingEntry;
}
/** "Statements for the account ending 2300 are Northwind's", remembered from a fix. */
export interface StatementCorrection {
  last4: string;
  company: string;
}
export async function statementCorrections(invoke?: Invoke): Promise<StatementCorrection[]> {
  return (await (await resolve(invoke))("statement_corrections")) as StatementCorrection[];
}
export async function forgetStatementCorrection(last4: string, invoke?: Invoke): Promise<boolean> {
  return (await (await resolve(invoke))("forget_statement_correction", { last4 })) as boolean;
}
/** One 1099-B's gains, and the year's totals, read from the tax forms in the vault. */
export interface FormGains {
  documentId: number;
  name: string;
  shortTermCents: number;
  longTermCents: number;
}
export interface YearGains {
  year: number;
  shortTermCents: number;
  longTermCents: number;
  forms: FormGains[];
}
export async function gainsFromDocuments(year: number, invoke?: Invoke): Promise<YearGains> {
  return (await (await resolve(invoke))("gains_from_documents", { year })) as YearGains;
}
export async function filingLog(invoke?: Invoke): Promise<FilingEntry[]> {
  const list = await (await resolve(invoke))("filing_log");
  return Array.isArray(list) ? (list as FilingEntry[]) : [];
}
export async function clearFilingLog(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("clear_filing_log");
}
/** Whether to show, once, the tip that a folder can be watched for statements. */
export async function watchTipDue(invoke?: Invoke): Promise<boolean> {
  return (await (await resolve(invoke))("watch_tip_due")) === true;
}
export async function watchTipShown(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("watch_tip_shown");
}
/** Open a filed document (its path inside the Golden folder) in its own app. */
export async function openFiledDocument(path: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("open_filed_document", { path });
}

export interface SavedScenario {
  id: number;
  name: string;
  changes: Change[];
  descriptions: string[];
  /** When this alternate plan last changed (YYYY-MM-DD); missing for old scenarios. */
  updated?: string;
}

/** One plan in the plans panel: the Base plan (id null) first, then each alternate. */
export interface PlanCard {
  id: number | null;
  name: string;
  updated: string;
  successRate: number | null;
  problem: string | null;
  viewing: boolean;
}
export async function planCards(runs: number, invoke?: Invoke): Promise<PlanCard[]> {
  return (await (await resolve(invoke))("plan_cards", { runs })) as PlanCard[];
}
/** Start an alternate plan (a copy of the Base plan) and view it. */
export async function newPlan(name: string, invoke?: Invoke): Promise<SavedScenario> {
  return (await (await resolve(invoke))("new_plan", { name })) as SavedScenario;
}
/** Whether one Base item is in one alternate plan. */
export interface ItemInPlan {
  plan: number;
  name: string;
  included: boolean;
  changed: boolean;
}
/** `key` is the plan setting ("household", "goals"), `list` the list in it ("streams", "" for goals). */
export async function itemPlans(key: string, list: string, id: string, invoke?: Invoke): Promise<ItemInPlan[]> {
  return (await (await resolve(invoke))("item_plans", { key, list, id })) as ItemInPlan[];
}
export async function setItemPlans(key: string, list: string, id: string, include: number[], invoke?: Invoke): Promise<ItemInPlan[]> {
  return (await (await resolve(invoke))("set_item_plans", { key, list, id, include })) as ItemInPlan[];
}
/** For the viewed alternate: item id to "changed" or "added". */
export async function itemStates(plan: number, key: string, list: string, invoke?: Invoke): Promise<Record<string, "changed" | "added">> {
  return (await (await resolve(invoke))("item_states", { plan, key, list })) as Record<string, "changed" | "added">;
}

/** Make an alternate's version of one item the Base plan's (other alternates get it unless they changed it). */
export async function useInBase(plan: number, key: string, list: string, id: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("use_in_base", { plan, key, list, id });
}
/** The plan being viewed: id null for the Base plan. */
export async function viewedPlan(invoke?: Invoke): Promise<{ id: number | null; name: string }> {
  return (await (await resolve(invoke))("viewed_plan", {})) as { id: number | null; name: string };
}
/** View a plan: an alternate's id, or null for the Base plan. */
export async function setActivePlan(plan: number | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_active_plan", { plan });
}
export interface CompareColumn {
  name: string;
  descriptions: string[];
  result: QuickPlanResult;
}
export async function listScenarios(invoke?: Invoke): Promise<SavedScenario[]> {
  return (await (await resolve(invoke))("list_scenarios")) as SavedScenario[];
}
export async function saveScenario(name: string, changes: Change[], invoke?: Invoke): Promise<SavedScenario> {
  return (await (await resolve(invoke))("save_scenario", { name, changes })) as SavedScenario;
}
export async function deleteScenario(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("delete_scenario", { id });
}
export async function renameScenario(id: number, name: string, invoke?: Invoke): Promise<SavedScenario> {
  return (await (await resolve(invoke))("rename_scenario", { id, name })) as SavedScenario;
}
export async function duplicateScenario(id: number, invoke?: Invoke): Promise<SavedScenario> {
  return (await (await resolve(invoke))("duplicate_scenario", { id })) as SavedScenario;
}
export async function moveScenario(id: number, by: number, invoke?: Invoke): Promise<SavedScenario[]> {
  return (await (await resolve(invoke))("move_scenario", { id, by })) as SavedScenario[];
}
export async function compareScenarios(ids: number[], runs: number, invoke?: Invoke): Promise<{ columns: CompareColumn[] }> {
  return (await (await resolve(invoke))("compare_scenarios", { ids, runs })) as { columns: CompareColumn[] };
}
export async function makePlan(id: number, invoke?: Invoke): Promise<Household> {
  return (await (await resolve(invoke))("make_plan", { id })) as Household;
}
export async function undoablePlan(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("undoable_plan")) as string | null;
}
export async function undoMakePlan(invoke?: Invoke): Promise<Household> {
  return (await (await resolve(invoke))("undo_make_plan")) as Household;
}

export interface AskAnswer {
  understood: boolean;
  text: string;
  facts: { label: string; cents: number }[];
  behind: { id: number; day: string; payee: string; memo: string; amountCents: number; category: string | null; account: string }[];
}
export async function ask(question: string, invoke?: Invoke): Promise<AskAnswer> {
  return (await (await resolve(invoke))("ask", { question })) as AskAnswer;
}

export interface CloseCheck {
  kind: string;
  text: string;
}
export interface CloseReport {
  month: string;
  closed: boolean;
  finished: boolean;
  incomeCents: number;
  spendingCents: number;
  netCents: number;
  count: number;
  issues: CloseCheck[];
  summary: string;
}
export async function monthCloseCheck(month: string, invoke?: Invoke): Promise<CloseReport> {
  return (await (await resolve(invoke))("month_close_check", { month })) as CloseReport;
}
export async function closeMonth(month: string, invoke?: Invoke): Promise<CloseReport> {
  return (await (await resolve(invoke))("close_month", { month })) as CloseReport;
}
export async function reopenMonth(month: string, invoke?: Invoke): Promise<CloseReport> {
  return (await (await resolve(invoke))("reopen_month", { month })) as CloseReport;
}

export interface SeppRow {
  method: "required_minimum" | "fixed_amortization";
  yearlyCents: number;
  level: boolean;
  earliestStopAge: number;
}

export async function sepp(balanceCents: number, age: number, rateBp: number, invoke?: Invoke): Promise<SeppRow[]> {
  return (await (await resolve(invoke))("sepp", { balanceCents, age, rateBp })) as SeppRow[];
}

export interface Bunching {
  years: number;
  taxEachYearCents: number;
  taxBunchedCents: number;
  savedCents: number;
  itemizesAnyway: boolean;
}

export async function dafBunching(
  filing: string,
  incomeCents: number,
  otherItemizedCents: number,
  givingCents: number,
  years: number,
  invoke?: Invoke,
): Promise<Bunching> {
  return (await (await resolve(invoke))("daf_bunching", { filing, incomeCents, otherItemizedCents, givingCents, years })) as Bunching;
}

/** City and county income taxes the plan knows (mirrors the engine's list). */
export const LOCALITIES: { key: string; name: string; state: string }[] = [
  { key: "nyc", name: "New York City (resident)", state: "NY" },
  { key: "yonkers", name: "Yonkers (resident surcharge)", state: "NY" },
  { key: "philadelphia", name: "Philadelphia (resident wage tax)", state: "PA" },
  { key: "pittsburgh", name: "Pittsburgh (resident)", state: "PA" },
  { key: "columbus", name: "Columbus, Ohio", state: "OH" },
  { key: "cleveland", name: "Cleveland, Ohio", state: "OH" },
  { key: "detroit", name: "Detroit (resident)", state: "MI" },
  { key: "baltimore", name: "Baltimore City", state: "MD" },
  { key: "montgomery_md", name: "Montgomery County, Maryland", state: "MD" },
  { key: "allegany_md", name: "Allegany County, Maryland", state: "MD" },
  { key: "anne_arundel_md", name: "Anne Arundel County, Maryland", state: "MD" },
  { key: "baltimore_county_md", name: "Baltimore County, Maryland", state: "MD" },
  { key: "calvert_md", name: "Calvert County, Maryland", state: "MD" },
  { key: "caroline_md", name: "Caroline County, Maryland", state: "MD" },
  { key: "carroll_md", name: "Carroll County, Maryland", state: "MD" },
  { key: "cecil_md", name: "Cecil County, Maryland", state: "MD" },
  { key: "charles_md", name: "Charles County, Maryland", state: "MD" },
  { key: "dorchester_md", name: "Dorchester County, Maryland", state: "MD" },
  { key: "frederick_md", name: "Frederick County, Maryland", state: "MD" },
  { key: "garrett_md", name: "Garrett County, Maryland", state: "MD" },
  { key: "harford_md", name: "Harford County, Maryland", state: "MD" },
  { key: "howard_md", name: "Howard County, Maryland", state: "MD" },
  { key: "kent_md", name: "Kent County, Maryland", state: "MD" },
  { key: "prince_georges_md", name: "Prince George\'s County, Maryland", state: "MD" },
  { key: "queen_annes_md", name: "Queen Anne\'s County, Maryland", state: "MD" },
  { key: "st_marys_md", name: "St. Mary\'s County, Maryland", state: "MD" },
  { key: "somerset_md", name: "Somerset County, Maryland", state: "MD" },
  { key: "talbot_md", name: "Talbot County, Maryland", state: "MD" },
  { key: "washington_md", name: "Washington County, Maryland", state: "MD" },
  { key: "wicomico_md", name: "Wicomico County, Maryland", state: "MD" },
  { key: "worcester_md", name: "Worcester County, Maryland", state: "MD" },
  { key: "adams_in", name: "Adams County, Indiana", state: "IN" },
  { key: "allen_in", name: "Allen County, Indiana", state: "IN" },
  { key: "bartholomew_in", name: "Bartholomew County, Indiana", state: "IN" },
  { key: "benton_in", name: "Benton County, Indiana", state: "IN" },
  { key: "blackford_in", name: "Blackford County, Indiana", state: "IN" },
  { key: "boone_in", name: "Boone County, Indiana", state: "IN" },
  { key: "brown_in", name: "Brown County, Indiana", state: "IN" },
  { key: "carroll_in", name: "Carroll County, Indiana", state: "IN" },
  { key: "cass_in", name: "Cass County, Indiana", state: "IN" },
  { key: "clark_in", name: "Clark County, Indiana", state: "IN" },
  { key: "clay_in", name: "Clay County, Indiana", state: "IN" },
  { key: "clinton_in", name: "Clinton County, Indiana", state: "IN" },
  { key: "crawford_in", name: "Crawford County, Indiana", state: "IN" },
  { key: "daviess_in", name: "Daviess County, Indiana", state: "IN" },
  { key: "dearborn_in", name: "Dearborn County, Indiana", state: "IN" },
  { key: "decatur_in", name: "Decatur County, Indiana", state: "IN" },
  { key: "dekalb_in", name: "DeKalb County, Indiana", state: "IN" },
  { key: "delaware_in", name: "Delaware County, Indiana", state: "IN" },
  { key: "dubois_in", name: "Dubois County, Indiana", state: "IN" },
  { key: "elkhart_in", name: "Elkhart County, Indiana", state: "IN" },
  { key: "fayette_in", name: "Fayette County, Indiana", state: "IN" },
  { key: "floyd_in", name: "Floyd County, Indiana", state: "IN" },
  { key: "fountain_in", name: "Fountain County, Indiana", state: "IN" },
  { key: "franklin_in", name: "Franklin County, Indiana", state: "IN" },
  { key: "fulton_in", name: "Fulton County, Indiana", state: "IN" },
  { key: "gibson_in", name: "Gibson County, Indiana", state: "IN" },
  { key: "grant_in", name: "Grant County, Indiana", state: "IN" },
  { key: "greene_in", name: "Greene County, Indiana", state: "IN" },
  { key: "hamilton_in", name: "Hamilton County, Indiana", state: "IN" },
  { key: "hancock_in", name: "Hancock County, Indiana", state: "IN" },
  { key: "harrison_in", name: "Harrison County, Indiana", state: "IN" },
  { key: "hendricks_in", name: "Hendricks County, Indiana", state: "IN" },
  { key: "henry_in", name: "Henry County, Indiana", state: "IN" },
  { key: "howard_in", name: "Howard County, Indiana", state: "IN" },
  { key: "huntington_in", name: "Huntington County, Indiana", state: "IN" },
  { key: "jackson_in", name: "Jackson County, Indiana", state: "IN" },
  { key: "jasper_in", name: "Jasper County, Indiana", state: "IN" },
  { key: "jay_in", name: "Jay County, Indiana", state: "IN" },
  { key: "jefferson_in", name: "Jefferson County, Indiana", state: "IN" },
  { key: "jennings_in", name: "Jennings County, Indiana", state: "IN" },
  { key: "johnson_in", name: "Johnson County, Indiana", state: "IN" },
  { key: "knox_in", name: "Knox County, Indiana", state: "IN" },
  { key: "kosciusko_in", name: "Kosciusko County, Indiana", state: "IN" },
  { key: "lagrange_in", name: "LaGrange County, Indiana", state: "IN" },
  { key: "lake_in", name: "Lake County, Indiana", state: "IN" },
  { key: "laporte_in", name: "LaPorte County, Indiana", state: "IN" },
  { key: "lawrence_in", name: "Lawrence County, Indiana", state: "IN" },
  { key: "madison_in", name: "Madison County, Indiana", state: "IN" },
  { key: "marion_in", name: "Marion County, Indiana", state: "IN" },
  { key: "marshall_in", name: "Marshall County, Indiana", state: "IN" },
  { key: "martin_in", name: "Martin County, Indiana", state: "IN" },
  { key: "miami_in", name: "Miami County, Indiana", state: "IN" },
  { key: "monroe_in", name: "Monroe County, Indiana", state: "IN" },
  { key: "montgomery_in", name: "Montgomery County, Indiana", state: "IN" },
  { key: "morgan_in", name: "Morgan County, Indiana", state: "IN" },
  { key: "newton_in", name: "Newton County, Indiana", state: "IN" },
  { key: "noble_in", name: "Noble County, Indiana", state: "IN" },
  { key: "ohio_in", name: "Ohio County, Indiana", state: "IN" },
  { key: "orange_in", name: "Orange County, Indiana", state: "IN" },
  { key: "owen_in", name: "Owen County, Indiana", state: "IN" },
  { key: "parke_in", name: "Parke County, Indiana", state: "IN" },
  { key: "perry_in", name: "Perry County, Indiana", state: "IN" },
  { key: "pike_in", name: "Pike County, Indiana", state: "IN" },
  { key: "porter_in", name: "Porter County, Indiana", state: "IN" },
  { key: "posey_in", name: "Posey County, Indiana", state: "IN" },
  { key: "pulaski_in", name: "Pulaski County, Indiana", state: "IN" },
  { key: "putnam_in", name: "Putnam County, Indiana", state: "IN" },
  { key: "randolph_in", name: "Randolph County, Indiana", state: "IN" },
  { key: "ripley_in", name: "Ripley County, Indiana", state: "IN" },
  { key: "rush_in", name: "Rush County, Indiana", state: "IN" },
  { key: "st_joseph_in", name: "St. Joseph County, Indiana", state: "IN" },
  { key: "scott_in", name: "Scott County, Indiana", state: "IN" },
  { key: "shelby_in", name: "Shelby County, Indiana", state: "IN" },
  { key: "spencer_in", name: "Spencer County, Indiana", state: "IN" },
  { key: "starke_in", name: "Starke County, Indiana", state: "IN" },
  { key: "steuben_in", name: "Steuben County, Indiana", state: "IN" },
  { key: "sullivan_in", name: "Sullivan County, Indiana", state: "IN" },
  { key: "switzerland_in", name: "Switzerland County, Indiana", state: "IN" },
  { key: "tippecanoe_in", name: "Tippecanoe County, Indiana", state: "IN" },
  { key: "tipton_in", name: "Tipton County, Indiana", state: "IN" },
  { key: "union_in", name: "Union County, Indiana", state: "IN" },
  { key: "vanderburgh_in", name: "Vanderburgh County, Indiana", state: "IN" },
  { key: "vermillion_in", name: "Vermillion County, Indiana", state: "IN" },
  { key: "vigo_in", name: "Vigo County, Indiana", state: "IN" },
  { key: "wabash_in", name: "Wabash County, Indiana", state: "IN" },
  { key: "warren_in", name: "Warren County, Indiana", state: "IN" },
  { key: "warrick_in", name: "Warrick County, Indiana", state: "IN" },
  { key: "washington_in", name: "Washington County, Indiana", state: "IN" },
  { key: "wayne_in", name: "Wayne County, Indiana", state: "IN" },
  { key: "wells_in", name: "Wells County, Indiana", state: "IN" },
  { key: "white_in", name: "White County, Indiana", state: "IN" },
  { key: "whitley_in", name: "Whitley County, Indiana", state: "IN" },
];

export interface RetireWhen {
  target: number;
  age: number | null;
  currentAge: number;
  tries: { age: number; successRate: number }[];
}

export async function retireWhen(target: number, invoke?: Invoke): Promise<RetireWhen> {
  return (await (await resolve(invoke))("retire_when", { target })) as RetireWhen;
}

/** Stocks by the first person's age, in basis points (9000 is 90%). */
export interface GlideRow {
  on: boolean;
  startStockBp: number;
  endStockBp: number;
  startAge: number;
  endAge: number;
}
export interface PlanOutcome {
  successRate: number;
  p50Cents: number;
  finalCents: number;
  lifetimeTaxesCents: number;
  depletedYear: number | null;
}
export interface GlideYear { year: number; age: number; stockShare: number; expectedReturn: number; volatility: number }
export interface GlideView {
  glide: GlideRow;
  /** Nothing entered: the path shown is Golden's default assumption. */
  assumed: boolean;
  classes: { stockReturn: number; stockVolatility: number; bondReturn: number; bondVolatility: number; correlation: number };
  planReturn: number;
  planVolatility: number;
  years: GlideYear[];
  fixed: PlanOutcome;
  glided: PlanOutcome;
  example: boolean;
}

/** The glide path compared with a fixed 60/40 mix; `glide` previews an unsaved edit. */
export async function glidePath(glide: GlideRow | null, invoke?: Invoke): Promise<GlideView> {
  return (await (await resolve(invoke))("glide_path", { glide })) as GlideView;
}
export async function saveGlidePath(glide: GlideRow | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("save_glide_path", { glide });
}

/** A what-if federal tax change; preset is "higher", "pre2018", "lower" or "custom". */
export interface TaxLawRow {
  on: boolean;
  preset: string;
  fromYear: number;
  rateChangeBp: number;
  pre2018Rates: boolean;
  deductionChangeBp: number;
}
export interface TaxLawPreset {
  key: string;
  label: string;
  detail: string;
  law: { fromYear: number; rateChange: number; pre2018Rates: boolean; deductionChange: number };
}
export interface TaxLawView {
  taxLaw: TaxLawRow;
  assumed: boolean;
  presets: TaxLawPreset[];
  todayRates: number[];
  changedRates: number[];
  todayLaw: PlanOutcome;
  changedLaw: PlanOutcome;
  years: { year: number; todayLawCents: number; changedLawCents: number }[];
  example: boolean;
}

/** The plan under today's tax law and under a change; `law` previews an unsaved edit. */
export async function taxLaw(law: TaxLawRow | null, invoke?: Invoke): Promise<TaxLawView> {
  return (await (await resolve(invoke))("tax_law", { law })) as TaxLawView;
}
export async function saveTaxLaw(law: TaxLawRow | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("save_tax_law", { law });
}

export interface RentBuyRequest {
  priceCents: number;
  downPaymentCents: number;
  mortgageRateBp: number;
  mortgageYears: number;
  carryingBp: number;
  upkeepBp: number;
  appreciationBp: number;
  sellingCostBp: number;
  monthlyRentCents: number;
  rentGrowthBp: number;
  investReturnBp: number;
  years: number;
}

export interface RentBuyOutcome {
  years: number;
  buyNetWorthCents: number;
  rentNetWorthCents: number;
  buyAdvantageCents: number;
  monthlyPaymentCents: number;
  breakEvenYear: number | null;
}

export async function rentVsBuy(req: RentBuyRequest, invoke?: Invoke): Promise<RentBuyOutcome> {
  return (await (await resolve(invoke))("rent_vs_buy", { req })) as RentBuyOutcome;
}

export interface HarvestPlan {
  zeroRateRoomCents: number;
  taxSavedCents: number;
  acaCliffCents: number;
  acaRoomCents: number;
  gainCrossesAcaCliff: boolean;
}

export async function harvestPlan(filing: string, incomeCents: number, gainsCents: number, householdSize: number, invoke?: Invoke): Promise<HarvestPlan> {
  return (await (await resolve(invoke))("harvest_plan", { filing, incomeCents, gainsCents, householdSize })) as HarvestPlan;
}

export type AssetClass = "stock" | "bond" | "cash" | "other";
export type RiskProfile = "conservative" | "moderate" | "aggressive";
export interface Holding {
  name: string;
  valueCents: number;
  class: AssetClass;
  expenseBp: number;
  singleStock: boolean;
  /** Set when entered as shares and a price. */
  ticker?: string;
  shares?: number;
  priceCents?: number;
  /** Day the price was typed (YYYY-MM-DD); Golden fetches no quotes. */
  priceDay?: string;
}
export interface Checkup {
  totalCents: number;
  mix: { class: AssetClass; share: number; target: number }[];
  stockGap: number;
  weightedFee: number;
  yearlyFeeCents: number;
  feeCost20yCents: number;
  flags: { name: string; share: number; reason: string }[];
}
export async function getHoldings(invoke?: Invoke): Promise<Holding[]> {
  return (await (await resolve(invoke))("holdings")) as Holding[];
}
/** Read a broker positions CSV into holdings (nothing is saved). */
export async function parseHoldings(text: string, invoke?: Invoke): Promise<Holding[]> {
  return (await (await resolve(invoke))("parse_holdings", { text })) as Holding[];
}
export async function saveHoldings(holdings: Holding[], invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("save_holdings", { holdings });
}
export async function investmentCheckup(risk: RiskProfile, invoke?: Invoke): Promise<Checkup> {
  return (await (await resolve(invoke))("investment_checkup", { risk })) as Checkup;
}

export async function exportPlanFile(invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("export_plan_file")) as string;
}
export async function importPlanFile(text: string, invoke?: Invoke): Promise<{ people: number; holdings: number }> {
  return (await (await resolve(invoke))("import_plan_file", { text })) as { people: number; holdings: number };
}

export interface VaultDoc {
  id: number;
  name: string;
  kind: string;
  year: number | null;
  added: string;
  size: number;
  fields: { label: string; cents: number }[];
  hasText?: boolean;
}
export async function vaultAdd(name: string, bytes: Uint8Array, invoke?: Invoke): Promise<VaultDoc> {
  return (await (await resolve(invoke))("vault_add", { name, bytes: Array.from(bytes) })) as VaultDoc;
}
export interface ReceiptTxn {
  id: number;
  day: string;
  payee: string;
  cents: number;
}

export interface ReceiptItem {
  documentId: number;
  name: string;
  merchant: string;
  totalCents: number | null;
  day: string | null;
  /** linked, suggested, duplicate or unmatched */
  status: string;
  linked: ReceiptTxn | null;
  candidates: ReceiptTxn[];
}

export interface ReceiptReport {
  autoLinked: number;
  items: ReceiptItem[];
}

export async function matchReceipts(invoke?: Invoke): Promise<ReceiptReport> {
  return (await (await resolve(invoke))("match_receipts")) as ReceiptReport;
}

export async function linkReceipt(documentId: number, txnId: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("link_receipt", { documentId, txnId });
}

export async function unlinkReceipt(documentId: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("unlink_receipt", { documentId });
}

export async function vaultList(query: string, invoke?: Invoke): Promise<VaultDoc[]> {
  return (await (await resolve(invoke))("vault_list", { query })) as VaultDoc[];
}
/** Read every document with no text again (scans added before text recognition could read them). */
export async function vaultReadAgain(invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("vault_read_again")) as number;
}
export async function vaultDelete(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("vault_delete", { id });
}
export async function vaultExport(id: number, invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("vault_export", { id })) as string;
}

export interface BankItem {
  itemId: string;
  institution: string;
  cursor: string;
  /** "active", "paused" or "login_required" */
  status: string;
  /** Day of the last sync that worked (YYYY-MM-DD); empty before the first. */
  lastSynced?: string;
  /** Why the last try failed; empty when it worked. */
  lastError?: string;
  /** Plaid's logo for the bank as a data: address; empty when it has none. */
  logo?: string;
  /** Plaid's brand colour for the bank ("#rrggbb"); empty when it has none. */
  color?: string;
}
export interface BankSyncReport {
  added: number;
  updated: number;
  removed: number;
  skipped: number;
  reconciled: number;
}
export interface BankOutcome {
  bank: string;
  report: BankSyncReport | null;
  error: string | null;
}
export interface BankLinkReturn {
  publicToken: string;
  institution: string;
}
export async function bankItems(invoke?: Invoke): Promise<BankItem[]> {
  return (await (await resolve(invoke))("bank_items")) as BankItem[];
}
/** Opens the bank sign-in page in the browser; the app is sent back a link when it finishes. */
/** Open Plaid's window to sign in to a linked bank again, keeping its history. */
export async function bankRelink(itemId: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("bank_relink", { itemId });
}
export async function bankConnect(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("bank_connect");
}
export async function bankFinishLink(publicToken: string, institution: string, invoke?: Invoke): Promise<BankSyncReport> {
  return (await (await resolve(invoke))("bank_finish_link", { publicToken, institution })) as BankSyncReport;
}
export async function bankSyncAll(invoke?: Invoke): Promise<BankOutcome[]> {
  return (await (await resolve(invoke))("bank_sync_all")) as BankOutcome[];
}
export async function bankSetPaused(itemId: string, paused: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("bank_set_paused", { itemId, paused });
}
export async function bankUnlink(itemId: string, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("bank_unlink", { itemId })) as number;
}
type BankListen = (event: string, handler: (e: { payload: BankLinkReturn }) => void) => Promise<() => void>;
/** Call `handler` when the person comes back from their bank's sign-in page. Returns a stop function. */
export async function onBankLink(handler: (r: BankLinkReturn) => void, listen?: BankListen): Promise<() => void> {
  let on = listen;
  if (!on) {
    if (!inTauri()) return () => {};
    on = (await import("@tauri-apps/api/event")).listen as unknown as BankListen;
  }
  return on("plaid-link", (e) => handler(e.payload));
}

export interface VestResult {
  valueCents: number;
  withheldCents: number;
  sharesSold: number;
  sharesKept: number;
  cashBackCents: number;
}
export async function getRsuVest(shares: number, priceCents: number, federalRate: number, otherRate: number, invoke?: Invoke): Promise<VestResult> {
  return (await (await resolve(invoke))("rsu_vest", { shares, priceCents, federalRate, otherRate })) as VestResult;
}
export interface EsppResult {
  purchasePriceCents: number;
  shares: number;
  leftoverCents: number;
  discountGainCents: number;
}
export async function getEsppPurchase(
  contributionsCents: number,
  offeringCents: number,
  purchaseCents: number,
  discount: number,
  lookback: boolean,
  invoke?: Invoke,
): Promise<EsppResult> {
  return (await (await resolve(invoke))("espp_purchase", { contributionsCents, offeringCents, purchaseCents, discount, lookback })) as EsppResult;
}

/** "Send feedback". Sending and signing happen in the desktop shell. */
export interface FeedbackInput {
  rating: number | null;
  category: "feature" | "issue" | "praise" | "other";
  message: string;
  email: string | null;
  /** "Send anonymously": no email is sent, and the service keeps none. */
  anonymous: boolean;
}

const EMAIL_RE = /^[^\s@"<>()[\],;:\\]+@(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$/i;
/** Blank, or an address in the shape the feedback service accepts (it checks again). */
export function feedbackEmailOk(email: string): boolean {
  const e = email.trim();
  return !e || (e.length <= 254 && EMAIL_RE.test(e) && !/^\.|\.\.|\.@/.test(e));
}

/** True when this build can send feedback (it carries a feedback key). */
export async function feedbackAvailable(invoke?: Invoke): Promise<boolean> {
  try {
    return (await (await resolve(invoke))("feedback_available")) === true;
  } catch {
    return false;
  }
}

export async function sendFeedback(input: FeedbackInput, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("send_feedback", { input });
}

export interface SsaSummary {
  monthlyAt62Cents: number | null;
  monthlyAtFullRetirementCents: number | null;
  fullRetirementAge: number | null;
  monthlyAt70Cents: number | null;
}
export async function readSsaStatement(text: string, invoke?: Invoke): Promise<SsaSummary> {
  return (await (await resolve(invoke))("read_ssa_statement", { text })) as SsaSummary;
}
/** Sets a person's yearly Social Security; `claim` is "62", "fra" or "70". Returns the yearly cents. */
export async function applySsaStatement(text: string, person: number, claim: string, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("apply_ssa_statement", { text, person, claim })) as number;
}

export interface TermsAcceptance {
  version: string;
  /** The local day it was accepted, YYYY-MM-DD. */
  acceptedOn: string;
}
/** The terms version last accepted on this computer, or null if never. */
export async function termsAcceptance(invoke?: Invoke): Promise<TermsAcceptance | null> {
  return ((await (await resolve(invoke))("terms_acceptance")) as TermsAcceptance | null) ?? null;
}
export async function acceptTerms(version: string, invoke?: Invoke): Promise<TermsAcceptance> {
  return (await (await resolve(invoke))("accept_terms", { version })) as TermsAcceptance;
}
/** Close Golden, for someone who declines the terms. Does nothing outside the desktop app. */
export async function quitApp(): Promise<void> {
  if (!inTauri()) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow().close();
}

/** Where AI runs: "" until chosen at setup, then "local", "cloud" or "off". */
export type AiMode = "" | "local" | "cloud" | "off";
export type AiFeature = "assistant" | "categorize" | "explain";
export interface FeatureEngine {
  feature: AiFeature;
  engine: "local" | "cloud";
}
export interface AiSettings {
  mode: AiMode;
  features: FeatureEngine[];
  consented: boolean;
  /** Keep names, email addresses and phone numbers out of what goes to the cloud. */
  minimize: boolean;
}
export interface AiSettingsInput {
  mode: Exclude<AiMode, "">;
  features?: FeatureEngine[];
  /** True when the consent dialog was just accepted. */
  consent?: boolean;
  minimize?: boolean;
}
export interface AiNotice {
  kind: "credits_low" | "credits_used_up" | "unreachable" | "busy" | "paused" | "too_large" | "bad_answer" | "no_plan" | "licence" | "no_local";
  message: string;
  resetsAt: string | null;
}
export interface Credits {
  used: number;
  limit: number;
  resetsAt: string;
}
export interface CloudStatus {
  /** "on", "paid-only", "off" or "unreachable". */
  mode: string;
  hasLicence: boolean;
  /** "turtle-ai", "turtle-ai-ceevee", "trial" or "" when unknown. */
  plan: string;
  credits: Credits | null;
  problem: string | null;
  notice: AiNotice | null;
}
export async function aiSettings(invoke?: Invoke): Promise<AiSettings> {
  return (await (await resolve(invoke))("ai_settings")) as AiSettings;
}
export async function setAiSettings(input: AiSettingsInput, invoke?: Invoke): Promise<AiSettings> {
  return (await (await resolve(invoke))("set_ai_settings", { input: { features: [], consent: false, ...input } })) as AiSettings;
}
export async function aiNotice(invoke?: Invoke): Promise<AiNotice | null> {
  return (await (await resolve(invoke))("ai_notice")) as AiNotice | null;
}
export async function aiCloudStatus(invoke?: Invoke): Promise<CloudStatus> {
  return (await (await resolve(invoke))("ai_cloud_status")) as CloudStatus;
}

// In-app updates (src-tauri/src/updates.rs, fin_app::updates).
export interface UpdateSettings {
  /** False for builds made without an update address (local builds). */
  available: boolean;
  channel: "stable" | "nightly";
  autoCheck: boolean;
}
export interface UpdateInfo {
  version: string;
  notes: string | null;
  date: string | null;
}
export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}
export async function updateSettings(invoke?: Invoke): Promise<UpdateSettings> {
  return (await (await resolve(invoke))("update_settings")) as UpdateSettings;
}
export async function setUpdateAutoCheck(on: boolean, invoke?: Invoke): Promise<UpdateSettings> {
  return (await (await resolve(invoke))("set_update_auto_check", { on })) as UpdateSettings;
}
/** The update the last check found, or null. */
export async function pendingUpdate(invoke?: Invoke): Promise<UpdateInfo | null> {
  return ((await (await resolve(invoke))("pending_update")) as UpdateInfo | null) ?? null;
}
/** Ask the update server now. Null means Golden is up to date. */
export async function checkForUpdate(invoke?: Invoke): Promise<UpdateInfo | null> {
  return ((await (await resolve(invoke))("check_for_update")) as UpdateInfo | null) ?? null;
}
/** Download, verify, install and restart. Only returns if something went wrong (it throws). */
export async function installUpdate(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("install_update");
}
export type UpdateListen = (event: string, handler: (e: { payload: unknown }) => void) => Promise<() => void>;
/** Call `found` when an automatic check finds an update and `progress` while one downloads. Returns a stop function. */
export async function onUpdateEvents(
  found: (u: UpdateInfo) => void,
  progress: (p: UpdateProgress) => void,
  listen?: UpdateListen,
): Promise<() => void> {
  let on = listen;
  if (!on) {
    if (!inTauri()) return () => {};
    on = (await import("@tauri-apps/api/event")).listen as unknown as UpdateListen;
  }
  const a = await on("update-available", (e) => found(e.payload as UpdateInfo));
  const b = await on("update-progress", (e) => progress(e.payload as UpdateProgress));
  return () => {
    a();
    b();
  };
}
/** "12.3 of 48.0 MB", or "12.3 MB" when the size is unknown. */
export function progressLabel(p: UpdateProgress | null): string {
  if (!p) return "";
  const mb = (n: number) => (n / 1_000_000).toFixed(1);
  return p.total ? `${mb(p.downloaded)} of ${mb(p.total)} MB` : `${mb(p.downloaded)} MB`;
}

/** Scheduled database backups (Settings, Backups). Times are local, as "YYYY-MM-DDTHH:MM:SS". */
export type BackupFrequency = "off" | "daily" | "weekly" | "monthly";
export type BackupSettings = {
  frequency: BackupFrequency;
  /** 0 is Sunday. */
  weekday: number;
  dayOfMonth: number;
  hour: number;
  minute: number;
  /** null means Golden's own Backups folder. */
  folder: string | null;
  keep: number;
};
export type BackupStatus = {
  since: string | null;
  lastAttempt: string | null;
  lastSuccess: string | null;
  lastFile: string | null;
  lastBytes: number | null;
  lastError: string | null;
};
export type BackupFile = { path: string; name: string; taken: string; bytes: number };
export type BackupOverview = {
  settings: BackupSettings;
  status: BackupStatus;
  folder: string;
  defaultFolder: string;
  nextRun: string | null;
  /** The cloud service syncing the folder, when there is one. */
  cloudService: string | null;
  backups: BackupFile[];
};
export async function backupOverview(invoke?: Invoke): Promise<BackupOverview> {
  return (await (await resolve(invoke))("backup_overview")) as BackupOverview;
}
export async function setBackupSettings(settings: BackupSettings, invoke?: Invoke): Promise<BackupOverview> {
  return (await (await resolve(invoke))("set_backup_settings", { settings })) as BackupOverview;
}
export async function backUpNow(invoke?: Invoke): Promise<BackupOverview> {
  return (await (await resolve(invoke))("back_up_now")) as BackupOverview;
}
/** The folder the person picked, or null when they cancelled. */
export async function chooseBackupFolder(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("choose_backup_folder")) as string | null;
}
export async function openBackupFolder(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("open_backup_folder");
}

/** Settings, Assistants: assistant (MCP) access, what assistants read, and Claude Desktop setup. */
export type AssistantLogEntry = { at: number; tool: string; ok: boolean };
export type AssistantProposal = {
  id: string;
  at: number;
  change: { kind: string } & Record<string, unknown>;
  summary: string;
  reason: string;
  status: "pending" | "approved" | "declined" | "failed";
  result: string | null;
};
export type AssistantsPage = {
  access: { enabled: boolean; log: AssistantLogEntry[]; suggest: boolean; proposals: AssistantProposal[] };
  setup: {
    command: string;
    args: string[];
    configJson: string;
    claudeConfigPath: string | null;
    claudeHasGolden: boolean;
    warning: string | null;
  };
};
export async function assistantsPage(invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("assistants_page")) as AssistantsPage;
}
export async function setAssistantAccess(on: boolean, invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("set_assistant_access", { on })) as AssistantsPage;
}
export async function clearAssistantLog(invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("clear_assistant_log")) as AssistantsPage;
}
export async function addToClaudeDesktop(invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("add_to_claude_desktop")) as AssistantsPage;
}
export async function setAssistantSuggestions(on: boolean, invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("set_assistant_suggestions", { on })) as AssistantsPage;
}
export async function pendingSuggestions(invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("pending_suggestions")) as number;
}
export async function decideSuggestion(id: string, approve: boolean, invoke?: Invoke): Promise<AssistantsPage> {
  return (await (await resolve(invoke))("decide_suggestion", { id, approve })) as AssistantsPage;
}

export interface CategoryInfo {
  name: string;
  kind: "income" | "expense" | "transfer";
  lines: number;
  hidden: boolean;
  /** Same as `parent` (older name). */
  group: string | null;
  /** Its parent category when it is a subcategory. Two levels at most. */
  parent?: string | null;
  /** Its subcategories, when it is a parent. */
  children?: string[];
  /** Golden's own (Transfer): it can't be renamed, merged or hidden. */
  locked: boolean;
}
export interface MergeResult {
  moved: number;
  rulesRewritten: number;
}
/** Every category, with how many lines use it, its group, and whether it is hidden. */
export async function categoryList(invoke?: Invoke): Promise<CategoryInfo[]> {
  return (await (await resolve(invoke))("category_list")) as CategoryInfo[];
}
export async function addCategory(name: string, kind: string, group: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("add_category", { name, kind, group });
}
/** Rename everywhere: transactions, budgets, rules and settings. */
export async function renameCategory(old: string, newName: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("rename_category", { old, new: newName });
}
/** Move everything from one category into another; `rewriteRules` decides about remembered rules. */
export async function mergeCategory(from: string, into: string, rewriteRules: boolean, invoke?: Invoke): Promise<MergeResult> {
  return (await (await resolve(invoke))("merge_category", { from, into, rewriteRules })) as MergeResult;
}
export async function setCategoryHidden(name: string, hidden: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_category_hidden", { name, hidden });
}
export async function setCategoryGroup(name: string, group: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_category_group", { name, group });
}
/** Make a category a subcategory of `parent`, or top level with null. */
export async function setCategoryParent(name: string, parent: string | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_category_parent", { name, parent });
}
/** Drag and drop: put `name` under `parent` (null = top level) and save `order`, the list as now shown. */
export async function moveCategory(name: string, parent: string | null, order: string[], invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("move_category", { name, parent, order });
}
/** Subcategory -> parent, for every subcategory (starter parents included). */
export async function categoryParents(invoke?: Invoke): Promise<Record<string, string>> {
  return (await (await resolve(invoke))("category_parents")) as Record<string, string>;
}
export interface CategoryNode {
  name: string;
  kind: "income" | "expense" | "transfer";
  /** Spent or earned in the period, subcategories included. */
  cents: number;
  /** Filed on this category itself. */
  ownCents: number;
  budgetCents: number | null;
  /** The budget shown is its subcategories' sum. */
  budgetFromChildren: boolean;
  hidden: boolean;
  children: CategoryNode[];
}
export interface CategoryOverview {
  period: string;
  spentCents: number;
  budgetCents: number;
  incomeCents: number;
  expense: CategoryNode[];
  income: CategoryNode[];
  excluded: CategoryNode[];
}
/** The category tree with spending and budgets for the period containing `day`. */
export async function categoryOverview(day: string, grain: string, invoke?: Invoke, side?: SideFilter): Promise<CategoryOverview> {
  return (await (await resolve(invoke))("category_overview", withSide({ day, grain }, side))) as CategoryOverview;
}

export interface ChangeBatch {
  id: string;
  intro: string;
  proposals: AssistantProposal[];
}
export interface BatchOutcome {
  approved: number;
  declined: number;
  failed: string[];
}
/** For "tidy up my categories" and the like: a batch of changes to review, or null for a plain question. */
export async function askChanges(question: string, invoke?: Invoke): Promise<ChangeBatch | null> {
  return ((await (await resolve(invoke))("ask_changes", { question })) as ChangeBatch | null) ?? null;
}
/** Approve the chosen changes of a batch; the rest are declined. */
export async function decideAskBatch(batch: string, approve: string[], invoke?: Invoke): Promise<BatchOutcome> {
  return (await (await resolve(invoke))("decide_ask_batch", { batch, approve })) as BatchOutcome;
}

export interface WeeklyRecap {
  weekOf: string;
  spentCents: number;
  priorWeekCents: number;
  bills: { payee: string; cents: number; day: string }[];
  budget: { spentCents: number; budgetCents: number; monthGonePct: number } | null;
  moves: { kind: string; text: string; yearlyCents: number; page: string }[];
  seen: boolean;
}
/** Last week in a few lines, with saving moves found on this computer. */
export async function weeklyRecap(invoke?: Invoke): Promise<WeeklyRecap> {
  return (await (await resolve(invoke))("weekly_recap")) as WeeklyRecap;
}
export async function markRecapSeen(weekOf: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("mark_recap_seen", { weekOf });
}

export interface RecapNotice {
  on: boolean;
  email: string;
  lastSent?: string | null;
  confirmed: boolean;
}
/** "Email me on Mondays": the saved address and whether it is on and confirmed. */
export async function recapNotice(invoke?: Invoke): Promise<RecapNotice> {
  return (await (await resolve(invoke))("recap_notice")) as RecapNotice;
}
/** Turn the Monday email on (a confirmation email goes out first) or off. */
export async function setRecapNotice(on: boolean, email: string, invoke?: Invoke): Promise<RecapNotice> {
  return (await (await resolve(invoke))("set_recap_notice", { on, email })) as RecapNotice;
}

export interface TrashedTxn {
  id: number;
  deletedAt: string;
  day: string;
  payee: string;
  cents: number;
  account: string;
}
/** Move lines to Recently deleted, where they can be restored for 30 days. */
export async function deleteTransactions(ids: number[], invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("delete_transactions", { ids })) as number;
}
export async function recentlyDeleted(invoke?: Invoke): Promise<TrashedTxn[]> {
  return (await (await resolve(invoke))("recently_deleted")) as TrashedTxn[];
}
export async function restoreTransaction(id: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("restore_transaction", { id });
}

export interface HistoryEntry {
  id: number;
  at: string;
  what: string;
  who: string;
  canUndo: boolean;
}
/** Every change to one line (added, category, hidden, note, split…), newest first. */
export async function transactionHistory(id: number, invoke?: Invoke): Promise<HistoryEntry[]> {
  return (await (await resolve(invoke))("transaction_history", { id })) as HistoryEntry[];
}
/** Put a line back as it was before one change. */
export async function undoHistory(entry: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("undo_history", { entry });
}

export interface LookalikeGroup {
  key: string;
  names: { name: string; lines: number }[];
  suggested: string;
}
/** Names that look like the same merchant ("AMZN Mktp" and "Amazon.com"). */
export async function merchantLookalikes(invoke?: Invoke): Promise<LookalikeGroup[]> {
  return (await (await resolve(invoke))("merchant_lookalikes")) as LookalikeGroup[];
}
/** Show lines under `names` as `into`, now and on future imports. Returns lines changed. */
export async function mergeMerchants(names: string[], into: string, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("merge_merchants", { names, into })) as number;
}
export async function dismissLookalike(key: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("dismiss_lookalike", { key });
}

export interface SavedView {
  name: string;
  query: string;
  onlyUncategorized: boolean;
  side: string;
  days?: number;
  from?: string;
  to?: string;
}
export async function savedViews(invoke?: Invoke): Promise<SavedView[]> {
  return (await (await resolve(invoke))("saved_views")) as SavedView[];
}
/** Save a Transactions view under a name (replacing one with that name). */
export async function saveView(view: SavedView, invoke?: Invoke): Promise<SavedView[]> {
  return (await (await resolve(invoke))("save_view", { view })) as SavedView[];
}
export async function deleteView(name: string, invoke?: Invoke): Promise<SavedView[]> {
  return (await (await resolve(invoke))("delete_view", { name })) as SavedView[];
}

/** One year of investment values you entered (INV-02). */
export interface PortfolioYear {
  year: number;
  startCents?: number | null;
  endCents: number;
  addedCents: number;
}
export interface YearReturn {
  year: number;
  startCents: number;
  endCents: number;
  addedCents: number;
  gainCents: number;
  returnRate: number | null;
  sp500Rate: number | null;
}
export interface ReturnsReport {
  years: YearReturn[];
  yoursTotal: number | null;
  sp500Total: number | null;
  dataThrough: number;
}
export async function yearlyReturns(invoke?: Invoke): Promise<ReturnsReport> {
  return (await (await resolve(invoke))("yearly_returns")) as ReturnsReport;
}
export async function setPortfolioYear(year: PortfolioYear, invoke?: Invoke): Promise<ReturnsReport> {
  return (await (await resolve(invoke))("set_portfolio_year", { year })) as ReturnsReport;
}
export async function removePortfolioYear(year: number, invoke?: Invoke): Promise<ReturnsReport> {
  return (await (await resolve(invoke))("remove_portfolio_year", { year })) as ReturnsReport;
}
export async function suggestedAdded(year: number, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("suggested_added", { year })) as number;
}

/** The receipts folder Golden files and matches receipts from (TXN-09). */
export interface ReceiptFolder {
  path: string;
  lastScan?: string | null;
  lastAdded: number;
  lastMatched: number;
}
export interface ReceiptScan {
  added: number;
  matched: number;
  skipped: string[];
  more: boolean;
}
export async function receiptFolder(invoke?: Invoke): Promise<ReceiptFolder | null> {
  return (await (await resolve(invoke))("receipt_folder")) as ReceiptFolder | null;
}
export async function watchReceipts(path: string, invoke?: Invoke): Promise<ReceiptScan> {
  return (await (await resolve(invoke))("watch_receipts", { path })) as ReceiptScan;
}
export async function stopWatchingReceipts(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("stop_watching_receipts");
}

/** Stock option grants (INV-04). */
export type OptionKind = "iso" | "nso";
export interface StoredGrant {
  name: string;
  kind: OptionKind;
  shares: number;
  strikeCents: number;
  grantDate: string;
  cliffMonths: number;
  vestMonths: number;
  exercised: number;
  priceCents: number;
}
export interface GrantSummary {
  index: number;
  name: string;
  kind: OptionKind;
  vested: number;
  unvested: number;
  exercisable: number;
  exercisableSpreadCents: number;
  nextVest: string | null;
  nextVestShares: number;
  years: { year: number; shares: number; spreadCents: number }[];
}
export interface OptionsSummary {
  grants: GrantSummary[];
  amt: { wagesCents: number; filing: string; freeSpreadCents: number; isoSpreadCents: number; amtIfAllCents: number } | null;
}
export async function optionsSummary(invoke?: Invoke): Promise<OptionsSummary> {
  return (await (await resolve(invoke))("options_summary")) as OptionsSummary;
}
export async function optionGrants(invoke?: Invoke): Promise<StoredGrant[]> {
  return (await (await resolve(invoke))("option_grants")) as StoredGrant[];
}
export async function saveOptionGrant(index: number | null, grant: StoredGrant, invoke?: Invoke): Promise<OptionsSummary> {
  return (await (await resolve(invoke))("save_option_grant", { index, grant })) as OptionsSummary;
}
export async function deleteOptionGrant(index: number, invoke?: Invoke): Promise<OptionsSummary> {
  return (await (await resolve(invoke))("delete_option_grant", { index })) as OptionsSummary;
}
export async function addOptionsToPlan(invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("add_options_to_plan")) as number;
}

/** A scanned or downloaded document after Golden filed it. */
export interface FiledDoc {
  original: string;
  name: string;
  kind: string;
  filedAs: string | null;
  documentId: number | null;
  imported: ImportReport | null;
  duplicate: boolean;
  note: string | null;
  /** For one document cut out of a longer scan, which pages it was ("pages 3-4 of 7"). */
  pages?: string | null;
  /** For one document cut out of a longer file: that file's name and how many it made. */
  splitFrom?: string | null;
  splitCount?: number | null;
  /** What an investment statement changed. */
  changes?: StatementChanges | null;
}
export interface InboxReport {
  filed: FiledDoc[];
  /** [file name, reason] */
  failed: [string, string][];
  more: boolean;
}
/** Put a scan or download through the vault, naming, the Golden folder and import. A scan of
 * several documents comes back as one entry per document. */
export async function fileDocument(name: string, bytes: Uint8Array, invoke?: Invoke): Promise<FiledDoc[]> {
  return (await (await resolve(invoke))("file_document", { name, bytes: Array.from(bytes) })) as FiledDoc[];
}
export async function scanInbox(invoke?: Invoke): Promise<InboxReport | null> {
  return (await (await resolve(invoke))("scan_inbox")) as InboxReport | null;
}
export async function inboxFolder(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("inbox_folder")) as string | null;
}
/** Show the Golden folder ("root") or its Inbox ("inbox") in Finder or Explorer. */
export async function openGoldenFolder(which: "root" | "inbox", invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("open_golden_folder", { which });
}
/** Open the computer's own scanning app (Image Capture on a Mac). */
export async function openScannerApp(invoke?: Invoke): Promise<string> {
  return (await (await resolve(invoke))("open_scanner_app")) as string;
}

export interface ScannedBill {
  documentId: number;
  name: string;
  kind: string;
  biller: string;
  service: string;
  statementDate: string | null;
  dueDate: string | null;
  amountDueCents: number | null;
  minimumDueCents: number | null;
  last4: string | null;
  /** paid, suggested, due or overdue */
  status: string;
  paid: ReceiptTxn | null;
  candidates: ReceiptTxn[];
}
export interface BillReport {
  autoLinked: number;
  bills: ScannedBill[];
}
export async function matchBills(invoke?: Invoke): Promise<BillReport> {
  return (await (await resolve(invoke))("match_bills")) as BillReport;
}
export async function linkBill(documentId: number, txnId: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("link_bill", { documentId, txnId });
}
export async function unlinkBill(documentId: number, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("unlink_bill", { documentId });
}
/** File pages taken with the camera as one PDF scan. `stamp` names it until it is read. */
export async function fileScan(pages: Uint8Array[], stamp: string, invoke?: Invoke): Promise<FiledDoc[]> {
  return (await (await resolve(invoke))("file_scan", { pages: pages.map((p) => Array.from(p)), stamp })) as FiledDoc[];
}
/** Add a transaction by hand (money out is negative). The bank's copy takes it over later. */
export async function addTransaction(accountId: number, day: string, cents: number, payee: string, category: string | null, note: string, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("add_transaction", { accountId, day, cents, payee, category, note })) as number;
}
/** Change a hand-entered transaction's account, date, amount (negative = spent) and payee. */
export async function updateManualTransaction(id: number, accountId: number, day: string, cents: number, payee: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("update_manual_transaction", { id, accountId, day, cents, payee });
}
/** Correct the company Golden read on a bill; later bills that read the same get it too. */
export async function renameBiller(documentId: number, name: string, invoke?: Invoke): Promise<number> {
  return (await (await resolve(invoke))("rename_biller", { documentId, name })) as number;
}

/** A scanner Golden can scan from: on the network (AirScan) or, on Windows, plugged in. */
export interface Scanner {
  id: string;
  name: string;
  connection: string;
  feeder: boolean;
  duplex: boolean;
  glass: boolean;
}
export interface ScanOptions {
  source: "auto" | "feeder" | "glass";
  duplex: boolean;
  color: boolean;
  dpi: number;
}
export interface ScanResult {
  filed: FiledDoc[];
  pages: number;
  /** Why the scanner stopped early (a jam), when it did. */
  stopped: string | null;
}
/** The scanners Golden can see (takes a few seconds to listen on the network). */
export async function listScanners(invoke?: Invoke): Promise<Scanner[]> {
  return (await (await resolve(invoke))("list_scanners")) as Scanner[];
}
/** Scan from a scanner and file what comes out, one document per bill or statement. */
export async function scanWithScanner(scanner: Scanner, options: ScanOptions, stamp: string, invoke?: Invoke): Promise<ScanResult> {
  return (await (await resolve(invoke))("scan_with_scanner", { scanner, options, stamp })) as ScanResult;
}
/** The scanner and settings used last time. */
export async function scannerChoice(invoke?: Invoke): Promise<{ scanner: Scanner; options: ScanOptions } | null> {
  const raw = (await (await resolve(invoke))("scanner_choice")) as string | null;
  if (!raw) return null;
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

/** Company logos (opt-in): pictures from each company's own site, kept on this computer. */
export interface CompanyLogo {
  key: string;
  /** A data: address. */
  image: string;
}
export async function companyLogosOn(invoke?: Invoke): Promise<boolean> {
  return (await (await resolve(invoke))("company_logos_on")) as boolean;
}
/** Turning it off also deletes the pictures kept so far. */
export async function setCompanyLogos(on: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_company_logos", { on });
}
export async function companyLogoImages(invoke?: Invoke): Promise<CompanyLogo[]> {
  return (await (await resolve(invoke))("company_logo_images")) as CompanyLogo[];
}
/** Ask the sites of these brands (keys from brands.json) for their icons; returns those found. */
export async function downloadCompanyLogos(keys: string[], invoke?: Invoke): Promise<CompanyLogo[]> {
  return (await (await resolve(invoke))("download_company_logos", { keys })) as CompanyLogo[];
}
/** One category's money in a period of the budget grid. */
export interface GridCell { actualCents: number; plannedCents: number; source: "" | "set" | "budget" | "recurring" | "mixed" }
export interface GridRow { category: string; group: "income" | "fixed" | "flexible" | "nonMonthly"; dueDay: number | null; budgeted: boolean; cells: GridCell[] }
export interface BudgetGridData { grain: "month" | "year"; periods: string[]; current: number; rows: GridRow[] }
/** Income and spending by category per month or year: actuals behind, plans ahead. */
export async function budgetGrid(from: string, grain: "month" | "year", count: number, invoke?: Invoke, side?: SideFilter): Promise<BudgetGridData> {
  return (await (await resolve(invoke))("budget_grid", withSide({ from, grain, count }, side))) as BudgetGridData;
}
/** Plan monthly income for a category; 0 clears it. */
export async function setPlannedIncome(category: string, monthlyCents: number, invoke?: Invoke, side?: SideFilter): Promise<void> {
  await (await resolve(invoke))("set_planned_income", withSide({ category, monthlyCents }, side));
}
/** Plan an amount for some months ("YYYY-MM") of a category; null clears them. */
export async function setBudgetMonths(category: string, months: string[], cents: number | null, invoke?: Invoke, side?: SideFilter): Promise<void> {
  await (await resolve(invoke))("set_budget_months", withSide({ category, months, cents }, side));
}

/** Heirs and giving for the estate report, saved with the plan being viewed. */
export interface EstateSettings {
  /** Empty means the children in Settings > Family share equally. */
  heirs: EstateHeir[];
  charityBp: number;
  heirRateBp?: number;
  adminBp?: number;
  keepHome: boolean;
}

export interface EstateHeir {
  childId?: string;
  name: string;
  shareBp: number;
  relation: "child" | "grandchild" | "other";
}

export interface EstateLink {
  from: "deferred" | "taxable" | "roth" | "real" | "cash";
  to: string;
  cents: number;
}

export interface EstateHeirResult {
  name: string;
  shareBp: number;
  inheritedCents: number;
  inheritanceTaxCents: number;
  incomeTaxCents: number;
  netCents: number;
  iraPerYearCents: number;
}

export interface EstateReport {
  year: number;
  state: string;
  grossCents: number;
  /** Gross estate as [pre-tax, taxable, Roth, real assets, cash]. */
  assets: number[];
  debtsCents: number;
  finalReturnCents: number;
  adminCents: number;
  sellingCents: number;
  charityCents: number;
  charityFromDeferredCents: number;
  givingTaxSavedCents: number;
  federalExemptionCents: number;
  federalTaxCents: number;
  stateTaxCents: number;
  stateCliff: boolean;
  inheritanceTaxCents: number;
  heirIncomeTaxCents: number;
  dragCents: number;
  heirsCents: number;
  netLegacyCents: number;
  heirsShareOfIntended: number;
  stepUpGainCents: number;
  rothToHeirsCents: number;
  heirs: EstateHeirResult[];
  links: EstateLink[];
  notes: string[];
}

export interface EstateView {
  report: EstateReport;
  year: number;
  age: number;
  firstYear: number;
  lastYear: number;
  firstAge: number;
  settings: EstateSettings;
  heirsFromFamily: boolean;
  children: { id: string; name: string; relation: string }[];
  hasHome: boolean;
  couple: boolean;
  /** The plan counts one partner's death: the report is the survivor's estate. */
  firstDeath?: { who: string; year: number; survivor: string };
  /** No plan of the person's own yet: show the plan-setup prompt, never figures. */
  needsSetup?: boolean;
}

/** The estate report for the plan being viewed, in a year (the plan's last year by default). */
export async function estateReport(year: number | null, invoke?: Invoke): Promise<EstateView> {
  return (await (await resolve(invoke))("estate_report", { year })) as EstateView;
}

/** Save heirs and giving into the plan being viewed. */
export async function saveEstate(settings: EstateSettings, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("save_estate", { settings });
}

/** Couples household sync (HH-01): one household shared by two copies of Golden through a cloud folder. */
export interface LastSync {
  atMs: number;
  sent: number;
  received: number;
  conflicts: number;
  problems: string[];
  error?: string | null;
}
export interface HouseholdStatus {
  paired: boolean;
  folder: string | null;
  partners: string[];
  /** Confirmed partner devices that left the household. */
  partnersGone?: string[];
  phrase: string | null;
  last: LastSync | null;
}
export interface HouseholdInvite {
  code: string;
  folder: string;
}
export interface HouseholdJoined {
  phrase: string;
  licenceUsed: boolean;
}
export interface HouseholdPending {
  device: string;
  phrase: string;
}
export interface HouseholdConflict {
  id: number;
  table: string;
  gid: string;
  field: string;
  kept: unknown;
  lost: unknown;
}
export type Visibility = "shared" | "balance" | "private";
export async function householdStatus(invoke?: Invoke): Promise<HouseholdStatus> {
  return (await (await resolve(invoke))("household_status")) as HouseholdStatus;
}
export async function chooseHouseholdFolder(invoke?: Invoke): Promise<string | null> {
  return (await (await resolve(invoke))("choose_household_folder")) as string | null;
}
export async function startHousehold(folder: string, invoke?: Invoke): Promise<HouseholdInvite> {
  return (await (await resolve(invoke))("start_household", { folder })) as HouseholdInvite;
}
export async function newHouseholdInvite(invoke?: Invoke): Promise<HouseholdInvite> {
  return (await (await resolve(invoke))("new_household_invite")) as HouseholdInvite;
}
export async function joinHousehold(folder: string, code: string, invoke?: Invoke): Promise<HouseholdJoined> {
  return (await (await resolve(invoke))("join_household", { folder, code })) as HouseholdJoined;
}
export async function householdPending(invoke?: Invoke): Promise<HouseholdPending[]> {
  return (await (await resolve(invoke))("household_pending")) as HouseholdPending[];
}
export async function acceptHouseholdPartner(device: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("accept_household_partner", { device });
}
export async function leaveHousehold(invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("leave_household");
}
export async function removeHouseholdPartner(device: string, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("remove_household_partner", { device });
}
export async function householdSyncNow(invoke?: Invoke): Promise<unknown> {
  return await (await resolve(invoke))("household_sync_now");
}
export async function householdConflicts(invoke?: Invoke): Promise<HouseholdConflict[]> {
  return (await (await resolve(invoke))("household_conflicts")) as HouseholdConflict[];
}
export async function settleHouseholdConflict(id: number, useLost: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("settle_household_conflict", { id, useLost });
}
export async function setAccountVisibility(accountId: number, visibility: Visibility, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_account_visibility", { accountId, visibility });
}
export async function setTxnPrivate(id: number, isPrivate: boolean, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_txn_private", { id, private: isPrivate });
}

/** Mine, yours and ours for a couple, with each partner's own budgets (HH-01). */
export interface OwnerBudget {
  category: string;
  budgetCents: number;
  monthlyCents: number;
  spentCents: number;
}
export interface OwnerView {
  id: string;
  label: string;
  incomeCents: number;
  spendingCents: number;
  holdsCents: number;
  owesCents: number;
  byCategory: Record<string, number>;
  budgets: OwnerBudget[];
}
export interface MineYoursOurs {
  from: string;
  to: string;
  months: number;
  owners: OwnerView[];
}
export async function mineYoursOurs(from: string, to: string, invoke?: Invoke): Promise<MineYoursOurs> {
  return (await (await resolve(invoke))("mine_yours_ours", { from, to })) as MineYoursOurs;
}
export async function setOwnerBudget(owner: string, category: string, monthlyCents: number | null, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("set_owner_budget", { owner, category, monthlyCents });
}

// ---- Simulated futures (every Monte Carlo run of the plan being viewed) ----

export interface FutureSummary {
  /** Run number from 1; stable for the same runs and seed. */
  trial: number;
  /** 0 is the worst future, 100 the best. */
  percentile: number;
  finalCents: number;
  depletedYear: number | null;
  depletedAge: number | null;
  /** Savings at the end of each plan year. */
  balances: number[];
  averageReturn: number;
  earlyReturn: number;
  worstReturn: number;
  worstYear: number;
}

export interface FutureGroup {
  label: string;
  ranOut: boolean;
  fromCents: number;
  toCents: number;
  /** Positions in `SimulatedFutures.futures`. */
  members: number[];
}

export interface SimulatedFutures {
  example: boolean;
  defaultRuns: number;
  defaultSeed: number;
  runs: number;
  seed: number;
  successRate: number;
  realReturn: number;
  volatility: number;
  horizonAge: number;
  startYear: number;
  startAge: number;
  groups: FutureGroup[];
  /** Worst first. */
  futures: FutureSummary[];
  best: number;
  median: number;
  worst: number;
  depletionAges: { age: number; count: number }[];
  medianDepletionAge: number | null;
  typicalEarlyReturn: number;
}

export interface FutureYear {
  year: number;
  age: number;
  marketReturn: number;
  startCents: number;
  incomeCents: number;
  spendingCents: number;
  taxesCents: number;
  withdrawalsCents: number;
  endCents: number;
  short: boolean;
}

export interface FutureDetail {
  summary: FutureSummary;
  rows: FutureYear[];
  story: string[];
}

export async function simulatedFutures(runs: number | null, seed: number | null, invoke?: Invoke): Promise<SimulatedFutures> {
  return (await (await resolve(invoke))("simulated_futures", { runs, seed })) as SimulatedFutures;
}

export async function simulatedFuture(runs: number | null, seed: number | null, trial: number, invoke?: Invoke): Promise<FutureDetail> {
  return (await (await resolve(invoke))("simulated_future", { runs, seed, trial })) as FutureDetail;
}

// ---- Plan vs actual ----

export interface PlanVsActualSettings {
  /** yyyy-mm-dd, or null for the default. */
  start: string | null;
  /** Yearly inflation, or null for the default. */
  inflation: number | null;
}

export interface PlanMonthPoint {
  month: string;
  end: string;
  actualCents: number;
  netWorthCents: number;
  planCents: number;
  lowCents: number;
  highCents: number;
}

export interface PlanPathPoint {
  date: string;
  age: number;
  planCents: number;
  lowCents: number;
  highCents: number;
}

export interface PlanVsActual {
  example: boolean;
  start: string;
  defaultStart: string;
  startSource: "chosen" | "tracking" | "statements" | "today";
  inflation: number;
  defaultInflation: number;
  startSavingsCents: number;
  months: PlanMonthPoint[];
  aheadPath: PlanPathPoint[];
  aheadCents: number;
  aheadShare: number;
  status: "ahead" | "behind" | "on track" | "no data";
  withinRange: boolean;
  checkIns: { date: string; note: string; savingsCents: number; planCents: number }[];
}

export async function getPlanVsActual(invoke?: Invoke): Promise<PlanVsActual> {
  return (await (await resolve(invoke))("plan_vs_actual")) as PlanVsActual;
}

export async function savePlanVsActual(settings: PlanVsActualSettings, invoke?: Invoke): Promise<void> {
  await (await resolve(invoke))("save_plan_vs_actual", { settings });
}

export interface RateSlice {
  /** 0 for the part the standard deduction covers. */
  rate: number;
  cents: number;
}
export interface YearByRate {
  year: number;
  agiCents: number;
  taxableCents: number;
  slices: RateSlice[];
  taxCents: number;
  effectiveRate: number;
}
/** How much of each year's income falls in each federal bracket (2026 rules). */
export async function taxByRate(filing: Household["filing"], years: { year: number; agiCents: number }[], invoke?: Invoke): Promise<YearByRate[]> {
  return (await (await resolve(invoke))("tax_by_rate", { filing, years })) as YearByRate[];
}

export interface PastBalance {
  month: string;
  netWorthCents: number;
}
export interface PastImport {
  added: number;
  replaced: number;
  problems: string[];
  entries: PastBalance[];
}
export async function pastBalances(invoke?: Invoke): Promise<PastBalance[]> {
  return (await (await resolve(invoke))("past_balances")) as PastBalance[];
}
/** Adds pasted month-end net worth (a month, then an amount, one per line). */
export async function importPastBalances(text: string, invoke?: Invoke): Promise<PastImport> {
  return (await (await resolve(invoke))("import_past_balances", { text })) as PastImport;
}
export async function removePastBalance(month: string, invoke?: Invoke): Promise<PastBalance[]> {
  return (await (await resolve(invoke))("remove_past_balance", { month })) as PastBalance[];
}

/** One estate document on the checklist (see fin_app::estate_docs). */
export interface EstateDoc {
  kind: string;
  /** The person's name, or "" for the household. */
  person: string;
  /** "" not answered, "have", "update", "missing" or "na". */
  status: "" | "have" | "update" | "missing" | "na";
  /** Signed or last reviewed, YYYY-MM or YYYY-MM-DD. */
  reviewed: string;
  kept: string;
  contact: string;
  note: string;
}
/** A will worksheet: the choices to take to an attorney or a will-writing service. */
export interface WillPlan {
  person: string;
  executor: string;
  backupExecutor: string;
  guardian: string;
  backupGuardian: string;
  gifts: string;
  rest: string;
  wishes: string;
}
export interface EstateDocs { docs: EstateDoc[]; wills: WillPlan[] }
export async function getEstateDocuments(invoke?: Invoke): Promise<EstateDocs> {
  return (await (await resolve(invoke))("estate_documents")) as EstateDocs;
}
export async function saveEstateDocuments(docs: EstateDocs, invoke?: Invoke): Promise<EstateDocs> {
  return (await (await resolve(invoke))("save_estate_documents", { docs })) as EstateDocs;
}
