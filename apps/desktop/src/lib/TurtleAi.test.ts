import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import AiSetup from "./AiSetup.svelte";
import AiPanel from "./AiPanel.svelte";
import EngineChip from "./EngineChip.svelte";
import AiNoticeBanner from "./AiNoticeBanner.svelte";
import CloudConsent from "./CloudConsent.svelte";
import { DEFAULT_PRICING, type AiSettings } from "./api";
import { creditLine, creditPercent, resetDay } from "./ai";

afterEach(cleanup);

const features = [
  { feature: "assistant", engine: "cloud" },
  { feature: "categorize", engine: "local" },
  { feature: "explain", engine: "cloud" },
];
const unset: AiSettings = { mode: "", features: features as AiSettings["features"], consented: false, minimize: true };
const model = { ramGb: 16, id: "m", name: "Model", sizeMb: 2000, installed: true, path: "" };

/** A fake app: records calls, keeps the AI settings it is given. */
function fakeApp(start: AiSettings, cloud?: object) {
  let s = { ...start };
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "ai_settings") return s;
    if (cmd === "set_ai_settings") {
      const input = args!.input as { mode: AiSettings["mode"]; consent: boolean; features: AiSettings["features"]; minimize?: boolean };
      if (input.mode === "cloud" && !s.consented && !input.consent) throw new Error("Turning on Turtle AI cloud needs your OK first.");
      s = {
        mode: input.mode,
        consented: s.consented || input.consent,
        features: input.features.length ? input.features : s.features,
        minimize: input.minimize ?? s.minimize,
      };
      return s;
    }
    if (cmd === "ai_cloud_status")
      return cloud ?? { mode: "on", hasLicence: true, plan: "turtle-ai", credits: { used: 312, limit: 1000, resetsAt: "2026-12-01T00:00:00Z" }, problem: null, notice: null };
    if (cmd === "ai_notice") return null;
    if (cmd === "pricing") return DEFAULT_PRICING;
    if (cmd === "model_status") return model;
    if (cmd === "model_progress") return { running: false, downloadedMb: 0, totalMb: 0, error: "" };
    return null;
  };
  return { invoke, calls, now: () => s };
}

describe("First-run AI setup", () => {
  it("preselects on this computer and saves it", async () => {
    const app = fakeApp(unset);
    let done = false;
    render(AiSetup, { invoke: app.invoke, ondone: () => (done = true) });
    expect((screen.getByRole("radio", { name: /On this computer/ }) as HTMLInputElement).checked).toBe(true);
    expect((screen.getByRole("radio", { name: /Turtle AI cloud/ }) as HTMLInputElement).checked).toBe(false);
    await fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now().mode).toBe("local");
    expect(done).toBe(true);
  });

  it("asks for consent before turning cloud on", async () => {
    const app = fakeApp(unset);
    let done = false;
    render(AiSetup, { invoke: app.invoke, ondone: () => (done = true) });
    await fireEvent.click(screen.getByRole("radio", { name: /Turtle AI cloud/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByRole("dialog", { name: /Use Turtle AI cloud in Golden/ })).toBeTruthy();
    expect(screen.getByText("Account and routing numbers")).toBeTruthy();
    expect(app.now().mode).toBe("");
    await fireEvent.click(screen.getByRole("button", { name: "Turn on cloud AI" }));
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now()).toMatchObject({ mode: "cloud", consented: true, minimize: true });
    expect(done).toBe(true);
  });

  it("keeping it local from the consent dialog goes back to on this computer", async () => {
    const app = fakeApp(unset);
    render(AiSetup, { invoke: app.invoke, ondone: () => {} });
    await fireEvent.click(screen.getByRole("radio", { name: /Turtle AI cloud/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await fireEvent.click(screen.getByRole("button", { name: "Keep it on this computer" }));
    expect(screen.queryByRole("dialog", { name: /Use Turtle AI cloud/ })).toBeNull();
    expect((screen.getByRole("radio", { name: /On this computer/ }) as HTMLInputElement).checked).toBe(true);
    expect(app.now().mode).toBe("");
  });

  it("no AI for now is a choice too", async () => {
    const app = fakeApp(unset);
    render(AiSetup, { invoke: app.invoke, ondone: () => {} });
    await fireEvent.click(screen.getByRole("radio", { name: /No AI for now/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now().mode).toBe("off");
  });
});

describe("Settings, AI", () => {
  it("shows the per-feature switches and the credit meter in cloud mode", async () => {
    const app = fakeApp({ ...unset, mode: "cloud", consented: true });
    render(AiPanel, { invoke: app.invoke });
    expect((await screen.findByText(/312 of 1,000 used/)).textContent).toBe("312 of 1,000 used · resets 1 Dec");
    const cat = screen.getByRole("group", { name: "Categorize transactions" });
    const local = cat.querySelector("button")!;
    expect(local.getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(cat.querySelectorAll("button")[1]);
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now().features.find((f) => f.feature === "categorize")?.engine).toBe("cloud");
  });

  it("asks for consent the first time cloud is picked in Settings", async () => {
    const app = fakeApp({ ...unset, mode: "local" });
    render(AiPanel, { invoke: app.invoke });
    await fireEvent.click(await screen.findByRole("radio", { name: /Turtle AI cloud/ }));
    expect(screen.getByRole("dialog", { name: /Use Turtle AI cloud/ })).toBeTruthy();
    await fireEvent.click(screen.getByLabelText(/Keep names, email addresses/));
    await fireEvent.click(screen.getByRole("button", { name: "Turn on cloud AI" }));
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now()).toMatchObject({ mode: "cloud", consented: true, minimize: false });
  });

  it("switching back to cloud later needs no second consent", async () => {
    const app = fakeApp({ ...unset, mode: "local", consented: true });
    render(AiPanel, { invoke: app.invoke });
    await fireEvent.click(await screen.findByRole("radio", { name: /Turtle AI cloud/ }));
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByRole("dialog", { name: /Use Turtle AI cloud/ })).toBeNull();
    expect(app.now().mode).toBe("cloud");
  });

  it("offers Turtle AI to someone on the free credits", async () => {
    const app = fakeApp(
      { ...unset, mode: "cloud", consented: true },
      { mode: "on", hasLicence: true, plan: "trial", credits: { used: 12, limit: 50, resetsAt: "" }, problem: null, notice: null },
    );
    render(AiPanel, { invoke: app.invoke });
    const addon = await screen.findByTestId("addon");
    expect(addon.textContent).toMatch(/\$9\.97 a month/);
    expect(addon.textContent).toMatch(/billed on top of your Golden purchase/);
  });

  it("says cloud needs a licence when there is none", async () => {
    const app = fakeApp({ ...unset, mode: "cloud", consented: true }, { mode: "on", hasLicence: false, plan: "", credits: null, problem: null, notice: null });
    render(AiPanel, { invoke: app.invoke });
    expect(await screen.findByText(/Turtle AI cloud needs a Golden licence/)).toBeTruthy();
  });
});

describe("Consent dialog", () => {
  it("Escape cancels only the consent, not the window behind it", async () => {
    let cancelled = false;
    let behind = 0;
    const settingsEscape = (e: KeyboardEvent) => {
      if (e.key === "Escape") behind++;
    };
    window.addEventListener("keydown", settingsEscape);
    render(CloudConsent, { onaccept: () => {}, oncancel: () => (cancelled = true) });
    await fireEvent.keyDown(document.body, { key: "Escape" });
    window.removeEventListener("keydown", settingsEscape);
    expect(cancelled).toBe(true);
    expect(behind).toBe(0);
  });
});

describe("Engine chip", () => {
  it("is hidden unless cloud is on", async () => {
    const app = fakeApp({ ...unset, mode: "local" });
    render(EngineChip, { invoke: app.invoke });
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByTestId("engine-chip")).toBeNull();
  });
  it("switches Ask and What if between cloud and this computer", async () => {
    const app = fakeApp({ ...unset, mode: "cloud", consented: true });
    render(EngineChip, { invoke: app.invoke });
    const chip = await screen.findByTestId("engine-chip");
    expect(chip.textContent).toMatch(/Turtle AI cloud/);
    await fireEvent.click(chip);
    await fireEvent.click(screen.getByRole("menuitemradio", { name: /On this computer/ }));
    await new Promise((r) => setTimeout(r, 0));
    expect(app.now().features.find((f) => f.feature === "assistant")?.engine).toBe("local");
    expect((await screen.findByTestId("engine-chip")).textContent).toMatch(/On this computer/);
  });
});

describe("Cloud notices", () => {
  it("says the answer came from this computer", async () => {
    render(AiNoticeBanner, {
      invoke: async () => ({ kind: "credits_used_up", message: "Cloud credits are used up until 1 Dec. Answered on this computer instead.", resetsAt: null }),
    });
    expect((await screen.findByTestId("ai-notice")).textContent).toMatch(/used up until 1 Dec/);
  });
});

describe("credit helpers", () => {
  it("formats the meter", () => {
    const c = { used: 312, limit: 1000, resetsAt: "2026-12-01T00:00:00Z" };
    expect(creditLine(c)).toBe("312 of 1,000 used · resets 1 Dec");
    expect(creditPercent(c)).toBe(31);
    expect(creditPercent({ used: 2000, limit: 1000, resetsAt: "" })).toBe(100);
    expect(resetDay(null)).toBe("next month");
  });
});
