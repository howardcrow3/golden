import { describe, expect, it } from "vitest";
import { bankHealth } from "./bankHealth";

const base = { itemId: "i", institution: "Bank", cursor: "", status: "active" };

describe("bankHealth", () => {
  it("says when the bank last synced", () => {
    expect(bankHealth({ ...base, lastSynced: "2026-12-09" }, "2026-12-09")).toEqual({ level: "ok", text: "Last synced today." });
    expect(bankHealth({ ...base, lastSynced: "2026-12-08" }, "2026-12-09").text).toBe("Last synced yesterday.");
    expect(bankHealth(base, "2026-12-09").text).toBe("Not synced yet.");
  });
  it("warns when a bank has gone quiet", () => {
    const h = bankHealth({ ...base, lastSynced: "2026-11-20" }, "2026-12-09");
    expect(h.level).toBe("warn");
    expect(h.text).toContain("19 days ago");
  });
  it("flags a failed sync and a sign-in problem", () => {
    expect(bankHealth({ ...base, lastError: "Network down." }, "2026-12-09").level).toBe("bad");
    const h = bankHealth({ ...base, status: "login_required", lastSynced: "2026-12-01" }, "2026-12-09");
    expect(h.level).toBe("bad");
    expect(h.text).toContain("sign in again");
  });
});
