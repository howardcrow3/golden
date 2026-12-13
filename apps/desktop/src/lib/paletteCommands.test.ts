import { describe, expect, it } from "vitest";
import { buildCommands } from "./paletteCommands";
import type { TxnRow } from "./api";

const txn = (payee: string, cents: number, day = "2026-12-01", category: string | null = "Groceries") =>
  ({ id: 1, day, payee, merchant: null, memo: "", amountCents: cents, category, account: "Checking", hidden: false, splits: [] }) as unknown as TxnRow;

const ctx = {
  pages: ["Overview", "Transactions", "Import", "Retirement"],
  settings: ["Backups", "Privacy"],
  actions: [
    { id: "backup", label: "Back up now", words: "backup save copy" },
    { id: "hide", label: "Hide amounts", words: "privacy screen share" },
  ],
  txns: [txn("Safeway", -4_250), txn("SAFEWAY", -1_000, "2026-11-02"), txn("Shell Oil", -3_000, "2026-11-03", "Gas")],
};

describe("buildCommands", () => {
  it("lists screens and actions when empty, without settings or Ask", () => {
    const got = buildCommands("", ctx).map((c) => c.label);
    expect(got).toEqual(["Go to Overview", "Go to Transactions", "Go to Import", "Go to Retirement", "Back up now", "Hide amounts"]);
  });

  it("finds screens, settings and actions by words, best match first, and ends with Ask", () => {
    const got = buildCommands("back", ctx);
    expect(got[0]).toMatchObject({ kind: "action", action: "backup" });
    expect(got.some((c) => c.kind === "settings" && c.tab === "Backups")).toBe(true);
    expect(got.at(-1)).toEqual({ kind: "ask", label: "Ask: “back”", text: "back" });
  });

  it("finds payees once each, with a date, amount and category", () => {
    const got = buildCommands("safeway", ctx).filter((c) => c.kind === "txn");
    expect(got).toHaveLength(1);
    expect(got[0]).toMatchObject({ label: "Safeway", search: "Safeway" });
    expect(got[0].kind === "txn" && got[0].detail).toContain("$42.50");
  });

  it("always offers Ask, even when nothing else matches", () => {
    const got = buildCommands("how much did I spend on travel", ctx);
    expect(got).toEqual([{ kind: "ask", label: "Ask: “how much did I spend on travel”", text: "how much did I spend on travel" }]);
  });
});
