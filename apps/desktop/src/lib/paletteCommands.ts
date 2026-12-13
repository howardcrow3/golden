import type { TxnRow } from "./api";
import { filterTxns } from "./txnFilter";

/** One row in the ⌘K palette. */
export type Command =
  | { kind: "page"; label: string; page: string }
  | { kind: "settings"; label: string; tab: string }
  | { kind: "action"; label: string; action: string }
  | { kind: "txn"; label: string; detail: string; search: string }
  | { kind: "ask"; label: string; text: string };

export interface PaletteContext {
  pages: readonly string[];
  settings: readonly string[];
  actions: { id: string; label: string; words?: string }[];
  txns: TxnRow[];
}

const MAX_TXNS = 5;

/** 0 when every word of the query is in the text (a start-of-word hit ranks higher), else -1. */
function score(text: string, words: string[]): number {
  const hay = text.toLowerCase();
  let s = 0;
  for (const w of words) {
    const at = hay.indexOf(w);
    if (at < 0) return -1;
    s += at === 0 ? 3 : /\W/.test(hay[at - 1] ?? "") ? 2 : 1;
  }
  return s;
}

/**
 * What the palette shows for a query: screens, settings and actions that match, up to five
 * matching transactions (one per payee), and always "Ask" with the typed text last. An empty
 * query lists screens, then actions.
 */
export function buildCommands(query: string, ctx: PaletteContext): Command[] {
  const q = query.trim();
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const all: { c: Command; text: string }[] = [
    ...ctx.pages.map((p) => ({ c: { kind: "page", label: `Go to ${p}`, page: p } as Command, text: `${p} go to open page screen` })),
    ...ctx.actions.map((a) => ({ c: { kind: "action", label: a.label, action: a.id } as Command, text: `${a.label} ${a.words ?? ""}` })),
    ...ctx.settings.map((t) => ({ c: { kind: "settings", label: `Settings: ${t}`, tab: t } as Command, text: `${t} settings preferences` })),
  ];
  if (!words.length) return all.filter((x) => x.c.kind !== "settings").map((x) => x.c);
  const hits = all
    .map((x, i) => ({ ...x, i, s: score(x.text, words) }))
    .filter((x) => x.s >= 0)
    .sort((a, b) => b.s - a.s || a.i - b.i)
    .map((x) => x.c);
  const seen = new Set<string>();
  const txns: Command[] = [];
  for (const r of filterTxns(ctx.txns, q)) {
    const payee = (r.merchant || r.payee).trim();
    const key = payee.toLowerCase();
    if (!payee || seen.has(key)) continue;
    seen.add(key);
    const amount = (Math.abs(r.amountCents) / 100).toLocaleString(undefined, { style: "currency", currency: "USD" });
    txns.push({ kind: "txn", label: payee, detail: `${r.day} · ${amount}${r.category ? ` · ${r.category}` : ""}`, search: payee });
    if (txns.length >= MAX_TXNS) break;
  }
  return [...hits, ...txns, { kind: "ask", label: `Ask: “${q}”`, text: q }];
}
