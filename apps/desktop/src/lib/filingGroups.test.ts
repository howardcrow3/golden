import { describe, expect, it } from "vitest";
import type { FiledDoc, FilingEntry } from "./api";
import { addedNote, groupFilings, splitSummary } from "./filingGroups";

const entry = (over: Partial<FilingEntry>): FilingEntry => ({
  at: "2026-12-16 13:47",
  source: "Added",
  original: "Statement01312026.pdf",
  name: "x.pdf",
  kind: "Brokerage statement",
  filedAs: null,
  account: null,
  added: 0,
  already: 0,
  duplicate: false,
  note: null,
  error: null,
  ...over,
});

describe("groupFilings", () => {
  it("puts the documents cut out of one file under that file, in page order", () => {
    const log = [
      entry({ name: "c", splitFrom: "Statement01312026.pdf", splitCount: 3, pages: "pages 40-41 of 54" }),
      entry({ name: "a", splitFrom: "Statement01312026.pdf", splitCount: 3, pages: "pages 1-14 of 54" }),
      entry({ name: "b", splitFrom: "Statement01312026.pdf", splitCount: 3, pages: "pages 15-21 of 54" }),
      entry({ name: "w2", original: "w2.pdf", at: "2026-12-16 12:00" }),
    ];
    const g = groupFilings(log);
    expect(g).toHaveLength(2);
    expect(g[0].splitFrom).toBe("Statement01312026.pdf");
    expect(g[0].entries.map((e) => e.name)).toEqual(["a", "b", "c"]);
    expect(g[1].splitFrom).toBeNull();
    expect(splitSummary(g[0])).toMatch(/^Split Statement01312026.pdf into 3 documents\. Each is stored as its own file/);
  });

  it("keeps two adds of the same file apart", () => {
    const g = groupFilings([
      entry({ splitFrom: "s.pdf", splitCount: 2, at: "2026-12-16 13:47" }),
      entry({ splitFrom: "s.pdf", splitCount: 2, at: "2026-12-16 09:00" }),
    ]);
    expect(g).toHaveLength(2);
  });
});

describe("addedNote", () => {
  const doc = (over: Partial<FiledDoc>): FiledDoc => ({
    original: "s.pdf",
    name: "n.pdf",
    kind: "Bill",
    filedAs: null,
    documentId: 1,
    imported: null,
    duplicate: false,
    note: null,
    ...over,
  });
  it("says a file was split, and into how many", () => {
    const n = addedNote(
      [doc({ splitFrom: "Statement01312026.pdf", splitCount: 2 }), doc({ splitFrom: "Statement01312026.pdf", splitCount: 2 })],
      0,
    );
    expect(n).toBe(
      "Filed 2 documents. Statement01312026.pdf held 2 statements or forms, so Golden split it into 2 separate files. See Just added below.",
    );
  });
  it("is empty when nothing new was filed", () => {
    expect(addedNote([doc({ duplicate: true })], 0)).toBe("");
    expect(addedNote([doc({})], 0)).toBe("Filed 1 document. See Just added below.");
  });
});
