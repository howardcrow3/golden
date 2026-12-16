// Logo images shared by every <Logo>: the bank logos Plaid sends with a bank connection, and,
// only when the person turned on Company logos, icons from each company's own site. With
// Company logos off nothing here asks the internet for anything.
// Accounts synced from a bank are named after it ("Chase Total Checking ••4821"), so a name
// that starts with a bank's name gets that bank's logo.
import { bankItems, companyLogoImages, companyLogosOn, downloadCompanyLogos, type BankItem, type CompanyLogo } from "./api";
import { normalize } from "./logos";

interface Entry {
  prefix: string;
  logo: string;
  color: string;
}

const state = $state<{ banks: Entry[]; companyOn: boolean; company: Record<string, string> }>({ banks: [], companyOn: false, company: {} });
let loaded = false;
const asked = new Set<string>();
let pending = new Set<string>();
let timer: ReturnType<typeof setTimeout> | null = null;

/** Remember whether Company logos is on and the pictures kept so far. */
export function setCompanyLogos(on: boolean, logos: CompanyLogo[] = []): void {
  state.companyOn = on;
  state.company = on ? Object.fromEntries(logos.map((l) => [l.key, l.image])) : {};
  if (!on) asked.clear();
}

/** A picture kept for this brand, if Company logos is on. */
export function companyImage(key: string | null | undefined): string | null {
  return (key && state.companyOn && state.company[key]) || null;
}

/** A <Logo> is showing this brand with no picture: if Company logos is on, ask for it (batched). */
export function wantCompanyLogo(key: string): void {
  if (!state.companyOn || state.company[key] || asked.has(key)) return;
  asked.add(key);
  pending.add(key);
  timer ??= setTimeout(() => {
    const keys = [...pending];
    pending = new Set();
    timer = null;
    downloadCompanyLogos(keys)
      .then((found) => {
        if (state.companyOn && found.length) state.company = { ...state.company, ...Object.fromEntries(found.map((l) => [l.key, l.image])) };
      })
      .catch(() => {});
  }, 800);
}

/** Remember the logos from a list of linked banks (Banks calls this whenever it loads them). */
export function setBankLogos(items: BankItem[]): void {
  state.banks = items
    .filter((i) => i.institution && (i.logo || i.color))
    .map((i) => ({ prefix: normalize(i.institution), logo: i.logo ?? "", color: i.color ?? "" }))
    // Longest first, so "Chase Business" wins over "Chase".
    .sort((a, b) => b.prefix.length - a.prefix.length);
}

/** Load the linked banks once, the first time a logo is drawn. Quietly does nothing outside the app. */
export function ensureLogos(): void {
  if (loaded) return;
  loaded = true;
  bankItems()
    .then(setBankLogos)
    .catch(() => {});
  companyLogosOn()
    .then(async (on) => setCompanyLogos(on, on ? await companyLogoImages() : []))
    .catch(() => {});
}

function bankFor(name: string | null | undefined): Entry | null {
  if (!name || !state.banks.length) return null;
  const text = normalize(name);
  return state.banks.find((b) => text.startsWith(b.prefix)) ?? null;
}

/** An image for this name, if a connection provided one. */
export function imageFor(name: string | null | undefined): string | null {
  return bankFor(name)?.logo || null;
}

/** The bank's own colour, if a connection provided one. */
export function colorFromBank(name: string | null | undefined): string | null {
  return bankFor(name)?.color || null;
}

/** For tests. */
export function resetLogos(): void {
  state.banks = [];
  state.companyOn = false;
  state.company = {};
  asked.clear();
  pending = new Set();
  if (timer) clearTimeout(timer);
  timer = null;
  loaded = false;
}
