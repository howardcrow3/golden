import { describe, expect, it } from "vitest";
import { ASSET_TILES, DEBT_TILES, amortizedPayment, cleanTicker, monthsText, monthsToClear, parseRate, parseShares } from "./addTiles";
import { ACCOUNT_KINDS, DEBT_KINDS, ESTIMATE_KINDS, HOLDING_KINDS } from "./api";

describe("add picker tiles", () => {
  it("has unique ids and only uses kinds the app accepts", () => {
    for (const tiles of [ASSET_TILES, DEBT_TILES]) {
      expect(new Set(tiles.map((t) => t.id)).size).toBe(tiles.length);
    }
    for (const t of ASSET_TILES) {
      if ("kind" in t.action) expect(HOLDING_KINDS as readonly string[]).toContain(t.action.kind);
    }
    for (const t of DEBT_TILES) {
      if ("kind" in t.action) expect(DEBT_KINDS as readonly string[]).toContain(t.action.kind);
    }
    expect(ACCOUNT_KINDS.length).toBeGreaterThan(3);
    for (const k of ESTIMATE_KINDS) expect(HOLDING_KINDS as readonly string[]).toContain(k);
  });

  it("marks only the bank tile as going online", () => {
    const online = ASSET_TILES.filter((t) => t.tag?.startsWith("Goes online")).map((t) => t.id);
    expect(online).toEqual(["bank"]);
  });
});

describe("debt math", () => {
  it("works out a payment the usual way", () => {
    expect(amortizedPayment(20_000_000, 600, 360)).toBe(119_911);
    expect(amortizedPayment(120_000, 0, 12)).toBe(10_000);
    expect(amortizedPayment(0, 600, 12)).toBeNull();
  });
  it("works out months to clear, or null when the payment can't", () => {
    expect(monthsToClear(120_000, 0, 10_000)).toBe(12);
    expect(monthsToClear(20_000_000, 600, 119_911)).toBe(360);
    expect(monthsToClear(1_000_000, 2400, 10_000)).toBeNull();
  });
  it("reads rates, shares and tickers", () => {
    expect(parseRate("6.5")).toBe(650);
    expect(parseRate("22.99%")).toBe(2299);
    expect(parseRate("")).toBe(0);
    expect(parseRate("abc")).toBeNull();
    expect(parseRate("120")).toBeNull();
    expect(parseShares("1,200.5")).toBe(1200.5);
    expect(parseShares("0")).toBeNull();
    expect(parseShares("x")).toBeNull();
    expect(cleanTicker(" vti ")).toBe("VTI");
    expect(cleanTicker("BRK.B")).toBe("BRK.B");
    expect(cleanTicker("not a ticker")).toBeNull();
  });
  it("says months in words", () => {
    expect(monthsText(1)).toBe("1 month");
    expect(monthsText(24)).toBe("2 years");
    expect(monthsText(304)).toBe("25 years 4 months");
  });
});
