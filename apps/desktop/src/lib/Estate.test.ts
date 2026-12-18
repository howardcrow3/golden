import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Estate from "./Estate.svelte";
import Reports from "./Reports.svelte";
import { sampleEstate } from "./estateFixture";

afterEach(cleanup);

function fake() {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "estate_report") {
      const v = sampleEstate();
      if (typeof args?.year === "number") {
        v.year = args.year as number;
        v.report.year = v.year;
      }
      return v;
    }
    if (cmd === "save_estate") return null;
    return [];
  };
  return { calls, invoke };
}

describe("estate report", () => {
  it("shows the tiles, the flow, the insights and each heir", async () => {
    const { invoke } = fake();
    render(Estate, { invoke });
    await screen.findByTestId("estate-tiles");
    expect(screen.getByTestId("estate-gross").textContent).toBe("$4.31M");
    expect(screen.getByTestId("estate-net").textContent).toBe("$3.77M");
    expect(screen.getByTestId("estate-flow")).toBeTruthy();
    expect(screen.getByTestId("estate-insights").textContent).toContain("Your heirs receive 84% of their intended portion.");
    const rows = screen.getByTestId("estate-heirs").querySelectorAll("tbody tr");
    expect([...rows].map((r) => r.querySelector("td")?.textContent)).toEqual(["Nora", "Leo"]);
    expect(screen.getByTestId("estate-notes").textContent).toContain("not legal or tax advice");
  });

  it("saves heirs and giving into the viewed plan and reloads", async () => {
    const { calls, invoke } = fake();
    render(Estate, { invoke });
    await fireEvent.click(await screen.findByTestId("estate-edit"));
    const charity = screen.getByTestId("estate-charity") as HTMLInputElement;
    expect(charity.value).toBe("20");
    await fireEvent.input(charity, { target: { value: "10" } });
    await fireEvent.click(screen.getByRole("button", { name: "Remove Leo" }));
    expect(screen.queryByRole("button", { name: /^save/i })).toBeNull();
    await fireEvent.click(screen.getByLabelText("Close"));
    await waitFor(() => expect(calls.some(([c]) => c === "save_estate")).toBe(true));
    const saved = calls.find(([c]) => c === "save_estate")![1]!.settings as { charityBp: number; heirs: { name: string }[] };
    expect(saved.charityBp).toBe(1000);
    expect(saved.heirs.map((h) => h.name)).toEqual(["Nora"]);
    await waitFor(() => expect(calls.filter(([c]) => c === "estate_report").length).toBe(2));
  });

  it("asks for another year when the slider moves", async () => {
    const { calls, invoke } = fake();
    render(Estate, { invoke });
    const slider = (await screen.findByLabelText("Year of the estate")) as HTMLInputElement;
    await fireEvent.change(slider, { target: { value: "2050" } });
    await waitFor(() => expect(calls.some(([c, a]) => c === "estate_report" && a?.year === 2050)).toBe(true));
  });

  it("says whose estate it is when the plan counts a partner's death", async () => {
    const invoke = async (cmd: string) => {
      if (cmd === "estate_report") return { ...sampleEstate(), firstDeath: { who: "You", year: 2061, survivor: "Sam" } };
      return [];
    };
    render(Estate, { invoke });
    await screen.findByTestId("estate-tiles");
    const notes = screen.getByTestId("estate-notes").textContent ?? "";
    expect(notes).toContain("counts your death in 2061");
    expect(notes).toContain("this is Sam's estate");
    expect(notes).not.toContain("both of you have died");
  });

  it("is a tab of Reports", async () => {
    const { invoke } = fake();
    render(Reports, { tab: "estate", invoke });
    await screen.findByTestId("estate-tiles");
    expect(screen.getByRole("button", { name: "Estate" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("asks for the plan instead of showing figures when there is no plan yet", async () => {
    const invoke = async (cmd: string) => (cmd === "estate_report" ? { ...sampleEstate(), needsSetup: true } : []);
    render(Estate, { invoke });
    const gate = await screen.findByTestId("plan-setup-gate");
    expect(gate.textContent).toContain("The estate report needs your plan.");
    expect(screen.queryByTestId("estate-tiles")).toBeNull();
    expect(screen.queryByTestId("estate-gross")).toBeNull();
    expect(document.body.textContent).not.toMatch(/\$\d/);
    let went = "";
    const on = (e: Event) => (went = String((e as CustomEvent).detail));
    window.addEventListener("golden:navigate", on);
    await fireEvent.click(screen.getByRole("button", { name: "Set up your plan" }));
    window.removeEventListener("golden:navigate", on);
    expect(went).toBe("Retirement");
  });
});

