import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import UpdateBanner from "./UpdateBanner.svelte";
import { progressLabel, type UpdateListen } from "./api";

afterEach(cleanup);

const update = { version: "0.2.0", notes: "Faster imports.\nNew tax tables.", date: null };

function fakeListen() {
  const handlers: Record<string, (e: { payload: unknown }) => void> = {};
  const listen: UpdateListen = async (event, h) => {
    handlers[event] = h;
    return () => delete handlers[event];
  };
  return { listen, emit: (event: string, payload: unknown) => handlers[event]?.({ payload }) };
}

describe("UpdateBanner", () => {
  it("shows nothing when no update is waiting", async () => {
    const { listen } = fakeListen();
    render(UpdateBanner, { invoke: async () => null, listen });
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByTestId("update-banner")).toBeNull();
  });

  it("offers an update found earlier, with its notes", async () => {
    const { listen } = fakeListen();
    render(UpdateBanner, { invoke: async () => update, listen });
    expect((await screen.findByTestId("update-banner")).textContent).toContain("Golden 0.2.0 is ready");
    await fireEvent.click(screen.getByTestId("update-notes-toggle"));
    expect(screen.getByTestId("update-notes").textContent).toContain("New tax tables.");
  });

  it("appears when an automatic check finds one, and Later hides it until the next", async () => {
    const { listen, emit } = fakeListen();
    render(UpdateBanner, { invoke: async () => null, listen });
    await new Promise((r) => setTimeout(r, 0));
    emit("update-available", update);
    await screen.findByTestId("update-banner");
    await fireEvent.click(screen.getByTestId("update-later"));
    expect(screen.queryByTestId("update-banner")).toBeNull();
    emit("update-available", { ...update, version: "0.2.1" });
    expect((await screen.findByTestId("update-banner")).textContent).toContain("0.2.1");
  });

  it("installs only on a press, shows progress, and reports a failure", async () => {
    const { listen, emit } = fakeListen();
    const calls: string[] = [];
    let fail: (e: Error) => void = () => {};
    const invoke = async (cmd: string) => {
      calls.push(cmd);
      if (cmd === "pending_update") return update;
      if (cmd === "install_update") return new Promise((_, reject) => (fail = reject));
      return null;
    };
    render(UpdateBanner, { invoke, listen });
    await screen.findByTestId("update-banner");
    expect(calls).not.toContain("install_update");
    await fireEvent.click(screen.getByTestId("update-install"));
    expect(calls).toContain("install_update");
    emit("update-progress", { downloaded: 12_300_000, total: 48_000_000 });
    expect((await screen.findByTestId("update-progress")).textContent).toContain("12.3 of 48.0 MB");
    fail(new Error("The update could not be downloaded"));
    expect((await screen.findByTestId("update-error")).textContent).toContain("could not be downloaded");
    expect(screen.getByTestId("update-install")).toBeTruthy();
  });
});

describe("progressLabel", () => {
  it("reads in megabytes", () => {
    expect(progressLabel(null)).toBe("");
    expect(progressLabel({ downloaded: 1_500_000, total: null })).toBe("1.5 MB");
    expect(progressLabel({ downloaded: 0, total: 2_000_000 })).toBe("0.0 of 2.0 MB");
  });
});
