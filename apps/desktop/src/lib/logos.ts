// Small round logos beside accounts, bills, subscriptions and merchants.
// Everything here works offline: a known company gets a circle in its own brand colour with its
// mark (a bundled Simple Icons drawing where one exists) or initial, anything else gets initials
// in a colour picked from its name. Nothing is fetched from here; real logo images come only from sources the person turned on
// (see `LogoSource`), and the circle is the fallback whenever an image is missing or fails.
import brandList from "./brands.json";

export type BrandKind = "bank" | "card" | "brokerage" | "loan" | "utility" | "phone" | "internet" | "insurance" | "merchant";

export interface Brand {
  key: string;
  name: string;
  kind: BrandKind;
  /** Background colour of the circle. */
  color: string;
  /** Text colour that reads on `color`. */
  fg: string;
  /** The company's own web address, for the opt-in logo download. */
  domain: string;
  /** Lower-case words that identify it in an account name or a bank's payee text. */
  match: string[];
  /** Letters for the circle when the first letter alone would not say who it is (AT&T, PG&E). */
  mark?: string;
  /** The brand's mark as one SVG path in a 24×24 box, from Simple Icons (CC0; the trademark stays the
   * brand's, see docs/legal/bundled-logos.md). Drawn in `fg` on `color`. */
  icon?: string;
}

export const BRANDS = brandList as Brand[];

/** Lower-case, every run of punctuation or spaces turned into one space ("AMZN Mktp US*2K3" → "amzn mktp us 2k3"). */
export function normalize(text: string): string {
  return ` ${text.toLowerCase().replace(/&/g, " ").replace(/[^a-z0-9]+/g, " ").trim()} `;
}

// Longest phrases first, so "apple card" wins over "apple" and "google fiber" over "google".
const PHRASES: { phrase: string; brand: Brand }[] = BRANDS.flatMap((brand) => brand.match.map((m) => ({ phrase: ` ${m} `, brand }))).sort(
  (a, b) => b.phrase.length - a.phrase.length,
);
const cache = new Map<string, Brand | null>();

/** The known company a name or payee belongs to, matching whole words only. */
export function findBrand(name: string | null | undefined): Brand | null {
  if (!name) return null;
  const hit = cache.get(name);
  if (hit !== undefined) return hit;
  const text = normalize(name);
  const found = PHRASES.find((p) => text.includes(p.phrase))?.brand ?? null;
  if (cache.size > 2000) cache.clear();
  cache.set(name, found);
  return found;
}

const SKIP = new Set(["the", "of", "and", "a", "an", "my", "sq", "tst", "pos", "ach", "dbt", "debit", "card", "purchase", "payment", "pmt", "www"]);

/** One or two letters for the circle: "Bank of America" → "BA", "netflix.com" → "N", "" → "?". */
export function initials(name: string | null | undefined): string {
  const words = (name ?? "")
    .replace(/['’]/g, "")
    .replace(/\.(com|net|org|co|io)\b/gi, "")
    .split(/[^A-Za-z0-9]+/)
    .filter((w) => w && !SKIP.has(w.toLowerCase()) && !/^\d+$/.test(w));
  if (!words.length) {
    const digit = (name ?? "").match(/[A-Za-z0-9]/);
    return digit ? digit[0].toUpperCase() : "?";
  }
  if (words.length === 1) return words[0][0].toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

/** Turtlebox-friendly fills for names we don't know; each takes white text (contrast ≥ 4.5:1). */
export const FALLBACK = ["#1f6fc5", "#c2541b", "#0a7d63", "#7a4cc2", "#b53a5b", "#2d6f8f", "#8a6a12", "#4f6b2a", "#5b5bd6", "#a0462a"];

/** A stable colour for any name: the same name always gets the same colour. */
export function colorFor(name: string): string {
  const s = normalize(name).trim();
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return FALLBACK[(h >>> 0) % FALLBACK.length];
}

/** White or near-black, whichever reads better on a "#rrggbb" fill. */
export function textOn(hex: string): string {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  const l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return 1.05 / (l + 0.05) >= (l + 0.05) / 0.05 ? "#ffffff" : "#111111";
}

export interface Mark {
  text: string;
  /** A bundled brand mark to draw instead of `text`. */
  icon: string | null;
  bg: string;
  fg: string;
  brand: Brand | null;
}

/** What to draw for a name when there is no image: a known company's first letter in its brand colours, otherwise one or two initials in a colour from the name. */
export function markFor(name: string | null | undefined): Mark {
  const brand = findBrand(name);
  if (brand) return { text: brand.mark ?? brand.name[0].toUpperCase(), icon: brand.icon ?? null, bg: brand.color, fg: brand.fg, brand };
  const label = (name ?? "").trim();
  return { text: initials(label), icon: null, bg: label ? colorFor(label) : "var(--line)", fg: "#ffffff", brand: null };
}
