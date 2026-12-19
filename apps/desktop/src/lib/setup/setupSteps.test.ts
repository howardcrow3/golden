import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import SetupBills from "./SetupBills.svelte";
import SetupHome from "./SetupHome.svelte";
import SetupPay from "./SetupPay.svelte";
import SetupSpending from "./SetupSpending.svelte";
import SetupTransfers from "./SetupTransfers.svelte";
import { billRows, cadenceLabel, dayOfMonth, isCardPayment, niceName, notPayRows, payRows, perMonth, spendGroups, transferRows } from "./setupData";

afterEach(cleanup);

const rec = (payee: string, typicalCents: number, yearlyCents: number, category?: string) => ({ payee, cadence: "monthly", typicalCents, timesSeen: 6, lastSeen: "2026-11-03", nextExpected: "2026-12-03", yearlyCents, category });
const recurring = [rec("ACME PAYROLL", 384000, 4608000), rec("NETFLIX.COM", -1549, -18588, "Subscriptions"), rec("PG&E", -21000, -252000, "Utilities"), rec("VANGUARD", -120000, -1440000, "Transfer")];

describe("setup data", () => {
  it("splits scheduled money into pay, bills and transfers", () => {
    expect(payRows(recurring).map((r) => r.payee)).toEqual(["ACME PAYROLL"]);
    expect(billRows(recurring).map((r) => r.payee)).toEqual(["PG&E", "NETFLIX.COM"]);
    expect(transferRows(recurring).map((r) => r.payee)).toEqual(["VANGUARD"]);
    expect(perMonth(-18588)).toBe(1549);
    expect(cadenceLabel("monthly")).toBe("Every month");
    expect(cadenceLabel("fortnightly")).toBe("Fortnightly");
  });
  it("tidies names, days of the month, card payments and merchant groups like the mocks", () => {
    expect(niceName("ACME CORP PAYROLL")).toBe("Acme Corp payroll");
    expect(niceName("Netflix")).toBe("Netflix");
    expect(niceName("PG&E")).toBe("PG&E");
    expect(niceName("VENMO J ORTIZ")).toBe("Venmo J Ortiz");
    expect(dayOfMonth("2026-12-01")).toBe("The 1st");
    expect(dayOfMonth("2026-12-22")).toBe("The 22nd");
    expect(dayOfMonth("2026-12-13")).toBe("The 13th");
    expect(isCardPayment(rec("AMEX PAYMENT", -1, -1))).toBe(true);
    expect(isCardPayment(rec("ALLY SAVINGS", -1, -1))).toBe(false);
    const l = (payee: string, c: number, category: string) => ({ payee, amountCents: -c, category });
    const g = spendGroups([l("Safeway", 600, "Groceries"), l("Costco", 300, "Groceries"), l("Trader Joe's", 200, "Groceries"), l("Aldi", 100, "Groceries"), l("Shell", 1500, "Transport")], 1);
    expect(g.map((x) => x.category)).toEqual(["Transport", "Groceries"]);
    expect(g[1]).toMatchObject({ merchants: "Safeway, Costco, Trader Joe's and 1 more", count: 4, monthlyCents: 1200 });
  });
});

describe("pay step", () => {
  const k401 = { ...rec("Participant Cur Yr", 32300, 839800), cadence: "every two weeks", account: "Fidelity 401k", accountKind: "retirement", pay: false };
  const payroll = { ...rec("ACME PAYROLL", 384000, 4608000), account: "Checking", accountKind: "checking", pay: true };
  const venmo = { ...rec("VENMO CASHOUT", 5000, 60000), account: "Checking", accountKind: "checking", pay: false };
  it("counts only money into checking or savings that wasn't marked not pay", () => {
    expect(payRows([k401, payroll, venmo]).map((r) => r.payee)).toEqual(["ACME PAYROLL"]);
    expect(notPayRows([k401, payroll, venmo]).map((r) => r.payee)).toEqual(["VENMO CASHOUT"]);
  });
  it("opens a deposit to its lines and statement, and marks one not pay", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "recurring") return [payroll, k401];
      if (cmd === "onboarding") return { payNames: {} };
      if (cmd === "recurring_lines") return [{ id: 1, day: "2026-11-03", account: "Checking", accountKind: "checking", payee: "ACME CORP PAYROLL PPD 8812", memo: "", cents: 384000, statement: { id: 7, name: "Chase checking 2026-11.pdf" } }];
      if (cmd === "vault_open" || cmd === "set_not_pay") return null;
      throw new Error(cmd);
    });
    render(SetupPay, { invoke });
    expect(await screen.findByText("Acme payroll")).toBeTruthy();
    expect(screen.queryByText("Participant Cur Yr")).toBeNull();
    await fireEvent.click(screen.getByText("Acme payroll"));
    expect(await screen.findByText("ACME CORP PAYROLL PPD 8812")).toBeTruthy();
    expect(calls.find(([c]) => c === "recurring_lines")![1]).toMatchObject({ payee: "ACME PAYROLL", moneyIn: true });
    await fireEvent.click(screen.getByRole("button", { name: "Chase checking 2026-11.pdf" }));
    expect(calls.find(([c]) => c === "vault_open")![1]).toEqual({ id: 7 });
    await fireEvent.click(screen.getByRole("button", { name: "Acme payroll is not pay" }));
    expect(calls.find(([c]) => c === "set_not_pay")![1]).toEqual({ payee: "ACME PAYROLL", notPay: true });
  });
});

describe("bills step", () => {
  it("totals bills a month and adds up what cancelling the marked ones saves", async () => {
    let marks: string[] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "recurring") return recurring;
      if (cmd === "cancel_marks") return marks;
      if (cmd === "set_cancel_mark") return (marks = args!.on ? [...marks, args!.payee as string] : marks.filter((m) => m !== args!.payee));
      throw new Error(cmd);
    });
    render(SetupBills, { invoke });
    expect(await screen.findByText("$225")).toBeTruthy();
    expect(screen.getByLabelText("2 found")).toBeTruthy();
    expect(screen.queryByText("VANGUARD")).toBeNull();
    await fireEvent.click(screen.getByRole("checkbox", { name: "Mark NETFLIX.COM to cancel" }));
    expect(await screen.findByText(/Cancelling the 1 you marked saves \$186 a year/)).toBeTruthy();
  });
});

describe("transfers step", () => {
  it("lists only money moved between your own accounts", async () => {
    render(SetupTransfers, { invoke: async () => recurring });
    expect(await screen.findByText("Vanguard")).toBeTruthy();
    expect(screen.getAllByText("$1,200")).toHaveLength(2);
    expect(screen.getByText("Saving")).toBeTruthy();
    expect(screen.queryByText("PG&E")).toBeNull();
  });
});

describe("spending step", () => {
  it("counts lines sorted for you, leaving out transfers and money in", async () => {
    const t = (id: number, amountCents: number, category: string | null) => ({ id, day: "2026-11-01", payee: "x", memo: "", amountCents, category, account: "A", note: "", tags: [], splits: [] });
    const lines = [t(1, -5000, "Groceries"), t(2, -2500, "Groceries"), t(3, -900, null), t(4, -120000, "Transfer"), t(5, 300000, "Paycheck")];
    const onnavigate = vi.fn();
    render(SetupSpending, { invoke: async () => lines, onnavigate });
    expect(await screen.findByText("67%")).toBeTruthy();
    expect(screen.getByText("1 transaction Golden wasn't sure about.")).toBeTruthy();
    expect(screen.getByText("Groceries")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Sort them now" }));
    expect(onnavigate).toHaveBeenCalledWith("Transactions");
  });
});
describe("home step", () => {
  it("fills what's owed from the mortgage statement, shows the equity and saves the home", async () => {
    const saved: unknown[] = [];
    const household = { people: [], streams: [], filing: "married_joint", state: "CA", spendingCents: 0, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, picks: {}, home: null };
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "household") return household;
      if (cmd === "accounts") return [{ id: 9, name: "Rocket Mortgage", kind: "mortgage", balanceCents: -31860000 }];
      if (cmd === "save_household") return saved.push(args!.household);
      throw new Error(cmd);
    });
    render(SetupHome, { invoke });
    const owed = (await screen.findByLabelText("Mortgage still owed")) as HTMLInputElement;
    await vi.waitFor(() => expect(owed.value).toBe("318600"));
    const worth = screen.getByLabelText("What the home is worth");
    await fireEvent.input(worth, { target: { value: "780,000" } });
    await fireEvent.change(worth, { target: { value: "780,000" } });
    expect(await screen.findByText("$461,400")).toBeTruthy();
    expect(screen.getByText("59% of the home is yours")).toBeTruthy();
    await vi.waitFor(() => expect(saved.length).toBe(1));
    expect((saved[0] as { home: { valueCents: number; mortgageBalanceCents: number } }).home).toMatchObject({ valueCents: 78000000, mortgageBalanceCents: 31860000 });
  });
  it("lists other homes and opens the real estate form for another", async () => {
    const { picker } = await import("../addPickerState.svelte");
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "household") return { people: [], streams: [], filing: "single", state: "CA", spendingCents: 0, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, picks: {}, home: null };
      if (cmd === "accounts") return [{ id: 4, name: "Lake cabin", kind: "property", balanceCents: 25000000 }];
      return null;
    });
    render(SetupHome, { invoke });
    expect(await screen.findByText("Lake cabin")).toBeTruthy();
    expect(screen.getByText("$250,000")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "+ Add another home" }));
    expect(picker).toMatchObject({ open: "asset", start: "home" });
  });
});
describe("household step", () => {
  it("starts the adults from the names on the pay and saves birth years, filing and state as you type", async () => {
    const { default: SetupHousehold } = await import("./SetupHousehold.svelte");
    const saved: { people: { name: string; birthDate: string }[]; state: string }[] = [];
    const household = { people: [], streams: [], filing: "married_joint", state: "", spendingCents: 0, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, picks: {}, home: null };
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "onboarding") return { stage: 3, stages: [], later: [], payNames: { "ACME PAYROLL": "Jordan", "RIVERSIDE PAYROLL": "Sam" } };
      if (cmd === "household") return household;
      if (cmd === "save_household") return saved.push(args!.household as (typeof saved)[number]);
      return null;
    });
    render(SetupHousehold, { invoke });
    expect(((await screen.findByLabelText("Adult 1 name")) as HTMLInputElement).value).toBe("Jordan");
    expect((screen.getByLabelText("Adult 2 name") as HTMLInputElement).value).toBe("Sam");
    expect(screen.getAllByText("From your statements")).toHaveLength(2);
    await fireEvent.input(screen.getByLabelText("Jordan born in"), { target: { value: "1984" } });
    await fireEvent.input(screen.getByLabelText("Sam born in"), { target: { value: "1986" } });
    await fireEvent.change(screen.getByLabelText("State you live in"), { target: { value: "CA" } });
    await vi.waitFor(() => expect(saved.at(-1)?.state).toBe("CA"), { timeout: 3000 });
    expect(saved.at(-1)!.people.map((p) => [p.name, p.birthDate.slice(0, 4)])).toEqual([["Jordan", "1984"], ["Sam", "1986"]]);
  });
  it("adds a dependent, such as a parent you support, and saves them as one", async () => {
    const { default: SetupHousehold } = await import("./SetupHousehold.svelte");
    const saved: { children?: { name: string; relationship?: string }[] }[] = [];
    const household = { people: [{ name: "Jordan", birthDate: "1984-07-01", retireAge: 65, ssAnnualCents: 0 }], streams: [], filing: "single", state: "CA", spendingCents: 0, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, picks: {}, home: null };
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "onboarding") return { stage: 3, stages: [], later: [], payNames: {} };
      if (cmd === "household") return household;
      if (cmd === "save_household") return saved.push(args!.household as (typeof saved)[number]);
      return null;
    });
    render(SetupHousehold, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "+ Add a dependent" }));
    await fireEvent.input(screen.getByLabelText("Child 1 name"), { target: { value: "Pat" } });
    expect((screen.getByLabelText("Pat is your") as HTMLSelectElement).value).toBe("dependent");
    await vi.waitFor(() => expect(saved.at(-1)?.children?.[0]).toMatchObject({ name: "Pat", relationship: "dependent" }), { timeout: 3000 });
  });
});
