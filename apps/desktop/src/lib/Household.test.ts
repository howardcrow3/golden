import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Household from "./Household.svelte";

afterEach(cleanup);

const none = { paired: false, folder: null, partners: [], phrase: null, last: null };

describe("Household", () => {
  it("starts a household and shows the invite code once", async () => {
    let started = false;
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status") return started ? { ...none, folder: "/cloud/Golden Household/ab" } : none;
      if (cmd === "start_household") {
        started = true;
        return { code: "ABCDE-FGHJK-MNPQR-STVWX-YZ0123", folder: "/cloud/Golden Household/ab" };
      }
      if (cmd === "household_pending" || cmd === "household_conflicts" || cmd === "accounts") return [];
    });
    render(Household, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Start a household" }));
    await fireEvent.input(screen.getByLabelText("Shared folder"), { target: { value: "/cloud" } });
    await fireEvent.click(screen.getByRole("button", { name: "Start and make an invite code" }));
    expect(invoke).toHaveBeenCalledWith("start_household", { folder: "/cloud" });
    expect((await screen.findByTestId("hh-invite")).textContent).toContain("ABCDE-FGHJK-MNPQR-STVWX-YZ0123");
  });

  it("joins with a code and shows the safety words", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status") return none;
      if (cmd === "join_household") return { phrase: "otter maple drum fig quilt raven", licenceUsed: true };
    });
    render(Household, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Join my partner" }));
    await fireEvent.input(screen.getByLabelText("Shared folder"), { target: { value: "/cloud" } });
    await fireEvent.input(screen.getByLabelText("Invite code"), { target: { value: "abcde fghjk" } });
    await fireEvent.click(screen.getByRole("button", { name: "Join" }));
    expect(invoke).toHaveBeenCalledWith("join_household", { folder: "/cloud", code: "abcde fghjk" });
    expect((await screen.findByTestId("hh-joined")).textContent).toContain("otter maple drum fig quilt raven");
    expect((await screen.findByRole("status")).textContent).toContain("licence covers this computer");
  });

  it("confirms a partner whose words match", async () => {
    let accepted = false;
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status")
        return accepted
          ? { paired: true, folder: "/f", partners: ["bb"], phrase: "otter maple drum fig quilt raven", last: { atMs: 0, sent: 3, received: 2, conflicts: 0, problems: [] } }
          : { ...none, folder: "/f" };
      if (cmd === "household_pending") return accepted ? [] : [{ device: "bb", phrase: "otter maple drum fig quilt raven" }];
      if (cmd === "accept_household_partner") accepted = true;
      if (cmd === "household_conflicts" || cmd === "accounts") return [];
      return null;
    });
    render(Household, { invoke });
    expect((await screen.findByTestId("hh-pending")).textContent).toContain("otter maple drum fig quilt raven");
    await fireEvent.click(screen.getByRole("button", { name: "The words match" }));
    expect(invoke).toHaveBeenCalledWith("accept_household_partner", { device: "bb" });
    expect(invoke).toHaveBeenCalledWith("household_sync_now");
    expect((await screen.findByTestId("hh-last")).textContent).toContain("sent 3, received 2");
  });

  it("lists conflicts to keep or switch back, and sets what each account shares", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status") return { paired: true, folder: "/f", partners: ["bb"], phrase: "a b c d e f", last: null };
      if (cmd === "household_pending") return [];
      if (cmd === "household_conflicts") return [{ id: 7, table: "txn", gid: "t", field: "category", kept: "Shopping", lost: "Gifts" }];
      if (cmd === "accounts") return [{ id: 1, name: "Joint", kind: "checking", balanceCents: 0, openingCents: 0, amountsReversed: null, side: "personal", visibility: "shared" }];
      return null;
    });
    render(Household, { invoke });
    const c = await screen.findByTestId("hh-conflicts");
    expect(c.textContent).toContain("category is now Shopping, replacing Gifts");
    await fireEvent.click(screen.getByRole("button", { name: "Switch back" }));
    expect(invoke).toHaveBeenCalledWith("settle_household_conflict", { id: 7, useLost: true });
    await fireEvent.change(screen.getByLabelText("Joint"), { target: { value: "balance" } });
    expect(invoke).toHaveBeenCalledWith("set_account_visibility", { accountId: 1, visibility: "balance" });
  });

  it("shows the app's reason when joining fails", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status") return none;
      if (cmd === "join_household") throw "This invite has expired. Ask your partner for a new code.";
    });
    render(Household, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Join my partner" }));
    await fireEvent.input(screen.getByLabelText("Shared folder"), { target: { value: "/cloud" } });
    await fireEvent.input(screen.getByLabelText("Invite code"), { target: { value: "x" } });
    await fireEvent.click(screen.getByRole("button", { name: "Join" }));
    expect((await screen.findByRole("alert")).textContent).toContain("expired");
  });
});

describe("Household leaving", () => {
  it("leaves after a second press, and removes a partner that left", async () => {
    let left = false;
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household_status")
        return left ? none : { paired: true, folder: "/f", partners: ["bb"], partnersGone: ["bb"], phrase: "a b c d e f", last: null };
      if (cmd === "leave_household") left = true;
      if (cmd === "household_pending" || cmd === "household_conflicts" || cmd === "accounts") return [];
      return null;
    });
    render(Household, { invoke });
    expect((await screen.findByTestId("hh-gone")).textContent).toContain("left the household");
    await fireEvent.click(screen.getByRole("button", { name: "Remove it and change the key" }));
    expect(invoke).toHaveBeenCalledWith("remove_household_partner", { device: "bb" });
    expect((await screen.findByRole("status")).textContent).toContain("key changed");
    await fireEvent.click(screen.getByRole("button", { name: "Leave the household…" }));
    await fireEvent.click(screen.getByRole("button", { name: "Leave the household" }));
    expect(invoke).toHaveBeenCalledWith("leave_household");
    expect(await screen.findByRole("button", { name: "Start a household" })).toBeTruthy();
  });
});
