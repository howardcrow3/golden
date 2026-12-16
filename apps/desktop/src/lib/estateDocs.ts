// The estate documents checklist: which papers a household usually needs, worked out from what
// Golden already knows (people, children, home, savings), merged with what the person has recorded.
import type { EstateDoc, EstateDocs, Household, WillPlan } from "./api";

export interface DocKind {
  kind: string;
  label: string;
  /** What it does, in a sentence. */
  what: string;
  /** One for each adult, or one for the household. */
  each: boolean;
}

export const DOC_KINDS: DocKind[] = [
  { kind: "will", label: "Will", what: "Says who gets what, who settles the estate, and who would raise children under 18.", each: true },
  { kind: "poa", label: "Durable financial power of attorney", what: "Lets someone you trust pay bills and manage accounts if you cannot.", each: true },
  { kind: "healthProxy", label: "Health care power of attorney", what: "Names who makes medical decisions for you if you cannot speak for yourself.", each: true },
  { kind: "livingWill", label: "Living will (advance directive)", what: "Records the care you want, or do not want, at the end of life.", each: true },
  { kind: "hipaa", label: "HIPAA authorization", what: "Lets doctors talk to the people you name about your health.", each: true },
  { kind: "beneficiaries", label: "Beneficiary forms", what: "Retirement accounts and life insurance go to the people on these forms, whatever the will says.", each: true },
  { kind: "guardian", label: "Guardian for children under 18", what: "Usually named in the will. Without one, a court chooses.", each: false },
  { kind: "trust", label: "Revocable living trust", what: "Can keep a home and accounts out of probate and private. Worth asking about for a larger estate or a home.", each: false },
  { kind: "tod", label: "Transfer-on-death on bank and brokerage accounts", what: "A simple way to pass accounts straight to someone without probate.", each: false },
  { kind: "deeds", label: "Deeds and titles", what: "How the home and cars are owned decides how they pass.", each: false },
  { kind: "lifeInsurance", label: "Life insurance policies", what: "Replaces income for people who depend on you.", each: false },
  { kind: "letter", label: "Letter of instruction", what: "Not legal, but a great help: where everything is, who to call, and your wishes for the funeral.", each: false },
  { kind: "digital", label: "List of accounts and digital access", what: "How someone finds and reaches your accounts, passwords manager and devices.", each: false },
];

export const STATUS_LABELS: Record<EstateDoc["status"], string> = {
  "": "Not answered",
  have: "Have it",
  update: "Needs updating",
  missing: "Don't have",
  na: "Not needed",
};

/** Years after which a document is due for a fresh look. */
export const REVIEW_YEARS = 5;
/** A trust is suggested once the estate passes this (or there is a home). */
export const TRUST_SUGGESTED_CENTS = 100_000_000;

export interface CheckRow {
  kind: string;
  label: string;
  what: string;
  /** The person's name, or "" for the household. */
  person: string;
  /** Golden suggests it for this household. */
  suggested: boolean;
  /** Why it is suggested, or why it may not be needed. */
  why: string;
  entry: EstateDoc;
  /** Why it is due for a fresh look, if it is. */
  due: string;
}

export function blankDoc(kind: string, person: string): EstateDoc {
  return { kind, person, status: "", reviewed: "", kept: "", contact: "", note: "" };
}

export function personName(p: { name: string }, i: number): string {
  return p.name.trim() || `Person ${i + 1}`;
}

function childBirthYear(c: { birthYear: number; birthDate?: string }): number {
  const y = c.birthDate ? Number(c.birthDate.slice(0, 4)) : NaN;
  return Number.isFinite(y) && y > 0 ? y : c.birthYear;
}

/** The checklist for a household, with what has been recorded merged in. */
export function buildChecklist(h: Pick<Household, "people" | "children" | "home" | "cashCents" | "taxableCents" | "traditionalCents" | "rothCents">, saved: EstateDocs, today: Date): CheckRow[] {
  const year = today.getFullYear();
  const people = h.people.length ? h.people.map(personName) : ["You"];
  const kids = h.children ?? [];
  const minors = kids.filter((c) => year - childBirthYear(c) < 18);
  const homeCents = h.home ? Math.max(0, h.home.valueCents - h.home.mortgageBalanceCents) : 0;
  const savings = (h.cashCents ?? 0) + (h.taxableCents ?? 0) + (h.traditionalCents ?? 0) + (h.rothCents ?? 0);
  const estate = savings + homeCents;
  const hasRetirement = (h.traditionalCents ?? 0) + (h.rothCents ?? 0) > 0;
  const dependants = minors.length > 0 || people.length > 1;
  const latestBirth = Math.max(0, ...kids.map(childBirthYear));

  const find = (kind: string, person: string) => saved.docs.find((d) => d.kind === kind && d.person === person);
  const rows: CheckRow[] = [];
  for (const k of DOC_KINDS) {
    let suggested = true;
    let why = "Every adult should have one.";
    if (k.kind === "beneficiaries") why = hasRetirement ? "You have retirement savings, and these forms decide who gets them." : "Check them on any retirement account, pension or life insurance.";
    if (k.kind === "guardian") {
      suggested = minors.length > 0;
      why = suggested ? `${minors.length === 1 ? "A child" : `${minors.length} children`} under 18.` : "No children under 18 are entered.";
    }
    if (k.kind === "trust") {
      suggested = estate >= TRUST_SUGGESTED_CENTS || homeCents > 0;
      why = homeCents > 0 ? "You own a home, which would otherwise go through probate." : suggested ? "Your estate is over $1 million." : "Often not needed for a smaller estate without a home.";
    }
    if (k.kind === "tod") why = "Quick to set up at your bank and brokerage.";
    if (k.kind === "deeds") {
      suggested = homeCents > 0 || Boolean(h.home);
      why = suggested ? "Check how the home is titled (joint, trust, transfer-on-death deed)." : "Only if you own a home or other property.";
    }
    if (k.kind === "lifeInsurance") {
      suggested = dependants;
      why = suggested ? "Someone depends on your income." : "Often not needed when no one depends on your income.";
    }
    if (k.kind === "letter" || k.kind === "digital") why = "Saves your family weeks of searching.";

    for (const person of k.each ? people : [""]) {
      const entry = { ...blankDoc(k.kind, person), ...(find(k.kind, person) ?? {}) };
      rows.push({ kind: k.kind, label: k.label, what: k.what, person, suggested, why, entry, due: dueReason(entry, k.kind, latestBirth, today) });
    }
  }
  return rows;
}

/** Why a document is due for a fresh look: it is old, or a child was born after it was signed. */
export function dueReason(entry: EstateDoc, kind: string, latestBirthYear: number, today: Date): string {
  if (entry.status !== "have" || !entry.reviewed) return "";
  const y = Number(entry.reviewed.slice(0, 4));
  const m = Number(entry.reviewed.slice(5, 7)) || 1;
  if (!Number.isFinite(y)) return "";
  if (["will", "beneficiaries", "guardian", "trust", "lifeInsurance"].includes(kind) && latestBirthYear > y) return `A child was born in ${latestBirthYear}, after it was last reviewed.`;
  const months = (today.getFullYear() - y) * 12 + (today.getMonth() + 1 - m);
  if (months >= REVIEW_YEARS * 12) return `Last reviewed ${Math.floor(months / 12)} years ago.`;
  return "";
}

export interface Summary {
  suggested: number;
  done: number;
  toDo: number;
  unanswered: number;
  due: number;
}

/** "Done" means you have it (and it is not due for review) or you decided it is not needed. */
export function summarize(rows: CheckRow[]): Summary {
  const s = rows.filter((r) => r.suggested);
  const done = s.filter((r) => (r.entry.status === "have" && !r.due) || r.entry.status === "na").length;
  return {
    suggested: s.length,
    done,
    toDo: s.filter((r) => r.entry.status === "missing" || r.entry.status === "update").length,
    unanswered: s.filter((r) => r.entry.status === "").length,
    due: rows.filter((r) => r.due).length,
  };
}

/** Put one row's entry into the saved list, dropping entries left blank. */
export function withEntry(saved: EstateDocs, entry: EstateDoc): EstateDocs {
  const blank = !entry.status && !entry.reviewed && !entry.kept && !entry.contact && !entry.note;
  const docs = saved.docs.filter((d) => !(d.kind === entry.kind && d.person === entry.person));
  return { ...saved, docs: blank ? docs : [...docs, entry] };
}

export function blankWill(person: string): WillPlan {
  return { person, executor: "", backupExecutor: "", guardian: "", backupGuardian: "", gifts: "", rest: "", wishes: "" };
}

/** A will worksheet filled in with sensible starting answers from the household. */
export function suggestedWill(person: string, others: string[], children: string[], hasMinors: boolean): WillPlan {
  const partner = others[0] ?? "";
  const kids = children.length === 1 ? children[0] : children.length ? `${children.join(", ")} in equal shares` : "";
  return {
    ...blankWill(person),
    executor: partner,
    guardian: hasMinors && partner ? partner : "",
    rest: partner ? `${partner}; if ${partner} dies first, ${kids || "[name someone]"}` : kids,
  };
}

/** The worksheet as text to copy or print for an attorney or a will-writing service. */
export function willText(w: WillPlan): string {
  const line = (label: string, v: string) => `${label}: ${v.trim() || "(not decided yet)"}`;
  return [
    `Will worksheet for ${w.person}`,
    "",
    line("Executor", w.executor),
    line("Backup executor", w.backupExecutor),
    line("Guardian for children under 18", w.guardian),
    line("Backup guardian", w.backupGuardian),
    "",
    "Particular gifts:",
    w.gifts.trim() || "(none)",
    "",
    line("Everything else goes to", w.rest),
    "",
    "Other wishes:",
    w.wishes.trim() || "(none)",
    "",
    "Prepared with Golden to take to an attorney or a will-writing service. It is not a will.",
  ].join("\n");
}
