import { describe, expect, it } from "vitest";
import { looksLikeChangeRequest } from "./askChanges";

describe("looksLikeChangeRequest", () => {
  it("matches the same requests as Golden", () => {
    expect(looksLikeChangeRequest("Tidy up my categories")).toBe(true);
    expect(looksLikeChangeRequest("suggest budgets for me")).toBe(true);
    expect(looksLikeChangeRequest("How much did I spend on groceries?")).toBe(false);
    expect(looksLikeChangeRequest("suggest a vacation spot")).toBe(false);
  });
});
