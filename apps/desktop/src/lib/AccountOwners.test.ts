import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import AccountOwners from "./AccountOwners.svelte";

afterEach(cleanup);

const accounts = [
  { id: 1, name: "Checking", kind: "checking", balanceCents: 0, openingCents: 0, amountsReversed: null, side: "personal", owner: "joint" },
  { id: 2, name: "Ben's Visa", kind: "credit", balanceCents: 0, openingCents: 0, amountsReversed: null, side: "personal", owner: "b2" },
];
const couple = [{ id: "a1", label: "Ana" }, { id: "b2", label: "Ben" }, { id: "joint", label: "Joint" }];

function fake(choices: unknown, fail = false) {
  return vi.fn(async (cmd: string) => {
    if (cmd === "owner_choices") return choices;
    if (cmd === "accounts") return accounts;
    if (cmd === "set_account_owner" && fail) throw new Error("That person isn't in the household.");
    return null;
  });
}

describe("AccountOwners", () => {
  it("stays hidden with one person", async () => {
    const invoke = fake([{ id: "a1", label: "Ana" }, { id: "joint", label: "Joint" }]);
    render(AccountOwners, { invoke });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("accounts"));
    expect(screen.queryByTestId("account-owners")).toBeNull();
  });

  it("shows each account's owner and saves a change", async () => {
    const invoke = fake(couple);
    render(AccountOwners, { invoke });
    const visa = (await screen.findByLabelText("Whose is Ben's Visa")) as HTMLSelectElement;
    expect(visa.value).toBe("b2");
    expect((screen.getByLabelText("Whose is Checking") as HTMLSelectElement).value).toBe("joint");
    await fireEvent.change(screen.getByLabelText("Whose is Checking"), { target: { value: "a1" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_account_owner", { accountId: 1, owner: "a1" }));
  });

  it("says why a change was refused", async () => {
    render(AccountOwners, { invoke: fake(couple, true) });
    await fireEvent.change(await screen.findByLabelText("Whose is Checking"), { target: { value: "a1" } });
    expect((await screen.findByRole("alert")).textContent).toContain("isn't in the household");
  });
});
