import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import RecapEmail from "./RecapEmail.svelte";

afterEach(cleanup);

function fake(start: { on: boolean; email: string; confirmed: boolean }, fail = false) {
  let state = { ...start, lastSent: null as string | null };
  const calls: [string, unknown][] = [];
  const invoke = async (c: string, a?: unknown) => {
    calls.push([c, a]);
    if (c === "recap_notice") return state;
    if (c === "set_recap_notice") {
      if (fail) throw "Couldn't reach the email service.";
      const { on, email } = a as { on: boolean; email: string };
      state = { ...state, on, email, confirmed: false };
      return state;
    }
  };
  return { invoke, calls };
}

describe("RecapEmail", () => {
  it("turns the Monday email on and asks the person to confirm", async () => {
    const f = fake({ on: false, email: "", confirmed: false });
    render(RecapEmail, { props: { invoke: f.invoke } });
    const input = await screen.findByLabelText("Email address for Monday emails");
    expect(screen.getByTestId("recap-email").textContent).toContain("never includes figures");
    await fireEvent.input(input, { target: { value: "pat@example.com" } });
    await fireEvent.click(screen.getByRole("button", { name: "Turn on" }));
    expect(f.calls).toContainEqual(["set_recap_notice", { on: true, email: "pat@example.com" }]);
    expect(await screen.findByText(/Check pat@example.com for a confirmation email/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Stop Monday emails" }));
    expect(f.calls).toContainEqual(["set_recap_notice", { on: false, email: "pat@example.com" }]);
    expect(await screen.findByRole("button", { name: "Turn on" })).toBeTruthy();
  });

  it("says when emails are confirmed, and shows errors", async () => {
    const f = fake({ on: true, email: "pat@example.com", confirmed: true }, true);
    render(RecapEmail, { props: { invoke: f.invoke } });
    expect(await screen.findByText(/emails pat@example.com on Mondays/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Stop Monday emails" }));
    expect((await screen.findByRole("alert")).textContent).toContain("Couldn't reach");
  });
});
