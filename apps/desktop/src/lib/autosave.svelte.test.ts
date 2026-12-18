import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Autosave } from "./autosave.svelte";

describe("Autosave", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves once, after the delay since the last change", async () => {
    const save = vi.fn(async () => {});
    const a = new Autosave(save, { delay: 600 });
    a.schedule();
    vi.advanceTimersByTime(400);
    a.schedule();
    vi.advanceTimersByTime(400);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(200);
    expect(save).toHaveBeenCalledTimes(1);
    expect(a.state).toBe("saved");
  });

  it("saves choices at once and flushes what's waiting on close", async () => {
    const save = vi.fn(async () => {});
    const a = new Autosave(save);
    a.schedule(true);
    await vi.advanceTimersByTimeAsync(0);
    expect(save).toHaveBeenCalledTimes(1);
    a.schedule();
    await a.flush();
    expect(save).toHaveBeenCalledTimes(2);
    expect(a.pending).toBe(false);
  });

  it("never runs two saves at once, and runs again for a change made during a save", async () => {
    let live = 0;
    let most = 0;
    const save = vi.fn(async () => {
      live++;
      most = Math.max(most, live);
      await new Promise((r) => setTimeout(r, 50));
      live--;
    });
    const a = new Autosave(save);
    const first = a.flush();
    const second = a.flush();
    await vi.advanceTimersByTimeAsync(200);
    await Promise.all([first, second]);
    expect(most).toBe(1);
    expect(save).toHaveBeenCalledTimes(2);
  });

  it("shows the error and recovers on the next save", async () => {
    let fail = true;
    const a = new Autosave(async () => {
      if (fail) throw new Error("Enter an amount.");
    });
    await a.flush();
    expect(a.state).toBe("error");
    expect(a.error).toBe("Enter an amount.");
    fail = false;
    await a.flush();
    expect(a.state).toBe("saved");
    expect(a.error).toBe("");
  });

  it("stays a draft while the save says nothing could be saved yet", async () => {
    let ready = false;
    const a = new Autosave(async () => ready, { draft: true });
    await a.flush();
    expect(a.state).toBe("draft");
    ready = true;
    await a.flush();
    expect(a.state).toBe("saved");
  });

  it("starts as a draft for a new item", () => {
    const a = new Autosave(async () => {}, { draft: true });
    expect(a.state).toBe("draft");
    a.schedule();
    a.draft();
    expect(a.pending).toBe(false);
  });
});
