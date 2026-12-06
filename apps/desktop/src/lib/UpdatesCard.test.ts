import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import UpdatesCard from "./UpdatesCard.svelte";

afterEach(cleanup);

function fake(over: Record<string, unknown> = {}) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  let settings = { available: true, channel: "stable", autoCheck: true };
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd in over) {
      const v = over[cmd];
      if (v instanceof Error) throw v;
      return v;
    }
    if (cmd === "update_settings") return settings;
    if (cmd === "set_update_auto_check") return (settings = { ...settings, autoCheck: args?.on as boolean });
    if (cmd === "check_for_update") return null;
    return null;
  };
  return { invoke, calls };
}

describe("UpdatesCard", () => {
  it("names the channel and keeps the automatic check switch", async () => {
    const { invoke, calls } = fake();
    render(UpdatesCard, { invoke });
    expect((await screen.findByTestId("updates-channel")).textContent).toBe("Stable releases");
    const box = screen.getByTestId("updates-auto") as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    expect(calls.find((c) => c.cmd === "set_update_auto_check")?.args).toEqual({ on: false });
  });

  it("says a nightly copy follows nightly builds", async () => {
    const { invoke } = fake({ update_settings: { available: true, channel: "nightly", autoCheck: true } });
    render(UpdatesCard, { invoke });
    expect((await screen.findByTestId("updates-channel")).textContent).toBe("Nightly builds");
  });

  it("checks on request and says when Golden is up to date", async () => {
    const { invoke } = fake();
    render(UpdatesCard, { invoke });
    await fireEvent.click(await screen.findByTestId("updates-check"));
    expect((await screen.findByTestId("updates-result")).textContent).toBe("Golden is up to date.");
  });

  it("offers Install when a check finds a version", async () => {
    const { invoke, calls } = fake({ check_for_update: { version: "0.2.0", notes: null, date: null } });
    render(UpdatesCard, { invoke });
    await fireEvent.click(await screen.findByTestId("updates-check"));
    expect((await screen.findByTestId("updates-result")).textContent).toBe("Golden 0.2.0 is available.");
    await fireEvent.click(screen.getByTestId("updates-install"));
    expect(calls.some((c) => c.cmd === "install_update")).toBe(true);
  });

  it("shows why a check failed", async () => {
    const { invoke } = fake({ check_for_update: new Error("Couldn't reach the update server.") });
    render(UpdatesCard, { invoke });
    await fireEvent.click(await screen.findByTestId("updates-check"));
    expect((await screen.findByTestId("updates-result")).textContent).toContain("Couldn't reach the update server");
  });

  it("explains a build without updates", async () => {
    const { invoke } = fake({ update_settings: { available: false, channel: "stable", autoCheck: true } });
    render(UpdatesCard, { invoke });
    expect((await screen.findByTestId("updates-unavailable")).textContent).toContain("built without automatic updates");
    expect(screen.queryByTestId("updates-check")).toBeNull();
  });
});
