import { describe, expect, it, vi } from "vitest";
import shellSource from "../../src-tauri/src/lib.rs?raw";
import { flushSync } from "svelte";
import { changed, domainsOf, notifying, onDataChange, READS, revision, track, WRITES, DOMAINS } from "./dataChanges.svelte";
import { resolveInvoke } from "./api";

const tick = () => new Promise((r) => setTimeout(r, 0));

/** The commands the shell offers, read from its generate_handler list. */
function shellCommands(): string[] {
  const src = shellSource as string;
  const list = src.slice(src.indexOf("generate_handler!["));
  const body = list.slice(0, list.indexOf("]"));
  return [...body.matchAll(/([a-z_]+::)?([a-z_]+)\s*,/g)].map((m) => m[2]);
}

describe("command table", () => {
  it("lists every shell command as a read or a write", () => {
    const cmds = shellCommands();
    expect(cmds.length).toBeGreaterThan(300);
    const missing = cmds.filter((c) => !(c in WRITES) && !READS.has(c));
    expect(missing, "add these to WRITES or READS in dataChanges.svelte.ts").toEqual([]);
  });

  it("never lists a command as both", () => {
    expect(Object.keys(WRITES).filter((c) => READS.has(c))).toEqual([]);
  });

  it("only names known domains", () => {
    for (const ds of Object.values(WRITES)) for (const d of ds) expect(DOMAINS).toContain(d);
  });

  it("maps writes to their domains, reads to none and unknown commands to everything", () => {
    expect(domainsOf("save_household")).toEqual(["household"]);
    expect(domainsOf("household")).toEqual([]);
    expect(domainsOf("brand_new_command")).toEqual([...DOMAINS]);
  });
});

describe("change signal", () => {
  it("bumps revisions once per tick and fires one window event", async () => {
    const seen: string[][] = [];
    const off = onDataChange([], (ds) => seen.push(ds));
    const before = revision("household");
    changed(["household"]);
    changed(["household", "accounts"]);
    await tick();
    expect(revision("household")).toBe(before + 1);
    expect(seen).toEqual([["household", "accounts"]]);
    off();
  });

  it("filters listeners by domain", async () => {
    const fn = vi.fn();
    const off = onDataChange(["goals"], fn);
    changed(["budgets"]);
    await tick();
    expect(fn).not.toHaveBeenCalled();
    changed(["goals"]);
    await tick();
    expect(fn).toHaveBeenCalledWith(["goals"]);
    off();
  });

  it("re-runs an effect that tracks the changed domain only", async () => {
    let runsHousehold = 0;
    let runsBudgets = 0;
    const stop = $effect.root(() => {
      $effect(() => {
        track("household");
        runsHousehold++;
      });
      $effect(() => {
        track("budgets");
        runsBudgets++;
      });
    });
    flushSync();
    expect([runsHousehold, runsBudgets]).toEqual([1, 1]);
    changed(["household"]);
    await tick();
    flushSync();
    expect([runsHousehold, runsBudgets]).toEqual([2, 1]);
    stop();
  });
});

describe("notifying invoke", () => {
  it("announces a successful write and stays quiet for reads and failures", async () => {
    const fn = vi.fn();
    const off = onDataChange([], fn);
    const raw = vi.fn(async (cmd: string) => {
      if (cmd === "set_goal") throw new Error("no");
      return 1;
    });
    const call = notifying(raw);
    await call("household");
    await tick();
    expect(fn).not.toHaveBeenCalled();
    await expect(call("set_goal")).rejects.toThrow("no");
    await tick();
    expect(fn).not.toHaveBeenCalled();
    await call("save_household", {});
    await tick();
    expect(fn).toHaveBeenCalledWith(["household"]);
    expect(notifying(call)).toBe(call);
    expect(notifying(raw)).toBe(call);
    off();
  });

  it("is what api functions use, so every screen's writes are announced", async () => {
    const fn = vi.fn();
    const off = onDataChange(["budgets"], fn);
    const call = await resolveInvoke(async () => null);
    await call("set_budget", {});
    await tick();
    expect(fn).toHaveBeenCalledTimes(1);
    off();
  });
});
