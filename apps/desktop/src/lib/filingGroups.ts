// Groups the filing log for the Documents screen: the documents cut out of one file (a
// combined statement, a stack of bills scanned in one pass) go together under that file, so
// one file added reads as one thing that happened, not as many unrelated rows.
import type { FiledDoc, FilingEntry } from "./api";

export interface FilingGroup {
  /** The file the person added, when it was cut into several documents. */
  splitFrom: string | null;
  at: string;
  source: string;
  entries: FilingEntry[];
}

/** Consecutive entries from one file filed at one time make one group; any other entry is a
 *  group of its own. The order of the log (newest first) is kept. */
export function groupFilings(log: FilingEntry[]): FilingGroup[] {
  const out: FilingGroup[] = [];
  for (const e of log) {
    const last = out[out.length - 1];
    if (e.splitFrom && last && last.splitFrom === e.splitFrom && last.at === e.at && last.source === e.source) {
      last.entries.push(e);
    } else {
      out.push({ splitFrom: e.splitFrom ?? null, at: e.at, source: e.source, entries: [e] });
    }
  }
  // Within a file, its documents in page order (the log is newest first).
  for (const g of out) if (g.splitFrom) g.entries.sort((a, b) => firstPage(a.pages) - firstPage(b.pages));
  return out;
}

function firstPage(pages: string | null | undefined): number {
  const m = /(\d+)/.exec(pages ?? "");
  return m ? Number(m[1]) : 0;
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** What happened to a split file, in words: "Split Statement01312026.pdf into 10 documents.
 *  Each is stored as its own file; the combined file isn't kept." */
export function splitSummary(g: FilingGroup): string {
  const n = g.entries[0]?.splitCount ?? g.entries.length;
  return `Split ${g.splitFrom} into ${plural(n, "document")}. Each is stored as its own file in your Golden folder; the combined file isn't kept.`;
}

/** The note after adding files: how many documents were filed, and which files were split. */
export function addedNote(done: FiledDoc[], csvFiled: number): string {
  const fresh = done.filter((d) => !d.duplicate);
  const filed = fresh.length + csvFiled;
  if (filed === 0) return "";
  const splits = new Map<string, number>();
  for (const d of fresh) if (d.splitFrom) splits.set(d.splitFrom, d.splitCount ?? (splits.get(d.splitFrom) ?? 0) + 1);
  const parts = [`Filed ${plural(filed, "document")}.`];
  for (const [file, n] of splits) parts.push(`${file} held ${n} statements or forms, so Golden split it into ${plural(n, "separate file")}.`);
  parts.push("See Just added below.");
  return parts.join(" ");
}
