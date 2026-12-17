import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import PlanSetupGate from "./PlanSetupGate.svelte";

afterEach(cleanup);

const body = createRawSnippet(() => ({ render: () => `<p data-testid="screen">$1,234,567</p>` }));

describe("plan setup gate", () => {
  it("asks for the plan and hides the screen's figures until a plan with money is saved", async () => {
    let needs = true;
    const invoke = async (cmd: string) => (cmd === "plan_needs_setup" ? needs : null);
    render(PlanSetupGate, { what: "Simulated futures", title: "Simulated futures", invoke, children: body });
    expect((await screen.findByTestId("plan-setup-gate")).textContent).toContain("Simulated futures needs your plan.");
    expect(screen.queryByTestId("screen")).toBeNull();
    expect(document.body.textContent).not.toMatch(/\$\d/);
    needs = false;
    window.dispatchEvent(new CustomEvent("golden:household-saved"));
    await screen.findByTestId("screen");
    expect(screen.queryByTestId("plan-setup-gate")).toBeNull();
  });

  it("shows nothing while it checks, then the screen when the plan is set up", async () => {
    let answer: ((v: boolean) => void) | null = null;
    const invoke = (cmd: string) => (cmd === "plan_needs_setup" ? new Promise<boolean>((r) => (answer = r)) : Promise.resolve(null));
    render(PlanSetupGate, { what: "Explore", invoke, children: body });
    expect(screen.queryByTestId("screen")).toBeNull();
    await waitFor(() => expect(answer).not.toBeNull());
    expect(screen.queryByTestId("screen")).toBeNull();
    answer!(false);
    await waitFor(() => expect(screen.getByTestId("screen")).toBeTruthy());
  });
});
