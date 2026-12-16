// Logo images the person's own connections provided, shared by every <Logo>. Today that is the
// bank logos Plaid sends with a bank connection; nothing here fetches anything from the internet.
// Accounts synced from a bank are named after it ("Chase Total Checking ••4821"), so a name
// that starts with a bank's name gets that bank's logo.
import { bankItems, type BankItem } from "./api";
import { normalize } from "./logos";

interface Entry {
  prefix: string;
  logo: string;
  color: string;
}

const state = $state<{ banks: Entry[] }>({ banks: [] });
let loaded = false;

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
  loaded = false;
}
