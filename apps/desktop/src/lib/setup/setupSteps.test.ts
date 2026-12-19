import { pickCategory, pickedCategory, pickerField } from "../pickCategory.test-helper";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import SetupHome from "./SetupHome.svelte";
import SetupPay from "./SetupPay.svelte";
import SetupSpending from "./SetupSpending.svelte";
import SetupTransfers from "./SetupTransfers.svelte";
import { billRows, cadenceLabel, dayOfMonth, guessCategory, isCardPayment, merchantName, niceName, looksLikeInvesting, looksLikePayroll, notPayRows, payLandsIn, payRows, perMonth, spendGroups, transferRows } from "./setupData";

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

describe("merchant names", () => {
  it("turns bank text into the names from Howard's statements and keeps transfers out of bills", () => {
    expect(merchantName("Paypal *Ny Times Nytim 402-935-7733 Ny Authid:092956vcc")).toBe("NY Times");
    expect(merchantName("Paypal *Netflix.com 402-935-7733 Ca Authid:204472vcc")).toBe("Netflix");
    expect(merchantName("Debit Liberty Mutual Ins Prem")).toBe("Liberty Mutual insurance");
    expect(merchantName("Debit Keybank Na Loan Pmt")).toBe("KeyBank loan");
    expect(merchantName("Debit JPMorgan Chase Ext Trnsfr")).toBe("Chase transfer");
    expect(merchantName("POS DEBIT TRADER JOE'S #123 SEATTLE WA")).toBe("Trader Joe's");
    expect(merchantName("ACME PAYROLL")).toBe("Acme payroll");
    expect(guessCategory("Debit Keybank Na Loan Pmt")).toBe("Mortgage");
    expect(guessCategory("Debit Acme Credit Union Loan Pmt")).toBe("Loan payment");
    expect(guessCategory("Debit Liberty Mutual Ins Prem")).toBe("Insurance");
    expect(guessCategory("Paypal *Ny Times Nytim 402-935-7733")).toBe("Subscriptions");
    const chase = rec("Debit JPMorgan Chase Ext Trnsfr", -61600, -739200);
    expect(billRows([chase])).toEqual([]);
    expect(transferRows([chase]).map((r) => r.payee)).toEqual([chase.payee]);
  });
});

describe("pay step with no paychecks found", () => {
  it("lists the money that came in, takes one as pay, adds pay by hand and reads paystubs", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    let sources: unknown[] = [];
    const t = (id: number, payee: string, amountCents: number, category: string | null) => ({ id, day: "2026-11-01", payee, memo: "", amountCents, category, account: "Checking", note: "", tags: [], splits: [] });
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "recurring") return [];
      if (cmd === "onboarding") return { payNames: {}, paySources: sources };
      if (cmd === "all_transactions") return [t(1, "ONLINE TRANSFER FROM HIGH TURTLE LLC", 800000, "Transfer"), t(2, "ONLINE TRANSFER FROM HIGH TURTLE LLC", 900000, "Transfer"), t(3, "AMAZON REFUND", 2500, null)];
      if (cmd === "accounts") return [{ id: 1, name: "Checking", kind: "checking" }];
      if (cmd === "save_pay_source") {
        const src = { ...(args!.source as object), id: `pay${sources.length + 1}` };
        sources = [...sources, src];
        return { payNames: {}, paySources: sources };
      }
      if (cmd === "add_paystub") {
        sources = [...sources, { id: "stub", label: "Acme Corp", whose: "", cadence: "semimonthly", netCents: 266400, grossCents: 400000, retirementCents: 32000, source: "paystub", documentId: 9, payDate: "2026-10-20", lines: [{ category: "Gross pay", cents: 400000 }, { category: "Federal income tax", cents: -42000 }, { category: "Social Security tax", cents: -24800 }, { category: "401(k)", cents: -32000 }, { category: "Other deductions", cents: -34800 }] }];
        return { payNames: {}, paySources: sources };
      }
      throw new Error(cmd);
    });
    render(SetupPay, { invoke });
    expect(await screen.findByText("Money that came in over the last year")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Transfer from High Turtle LLC is pay" }));
    const saved = calls.find(([c]) => c === "save_pay_source")![1]!.source as Record<string, unknown>;
    expect(saved).toMatchObject({ label: "Transfer from High Turtle LLC", cadence: "irregular", netCents: Math.round(1700000 / 12), source: "deposits" });
    expect(await screen.findByText("Pay you added")).toBeTruthy();
    // By hand.
    await fireEvent.click(screen.getByRole("button", { name: "Add pay by hand" }));
    await fireEvent.input(screen.getByLabelText("Pay from"), { target: { value: "Consulting" } });
    await fireEvent.input(screen.getByLabelText("Take-home each time"), { target: { value: "2,500" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(calls.filter(([c]) => c === "save_pay_source")[1][1]!.source).toMatchObject({ label: "Consulting", cadence: "biweekly", netCents: 250000, source: "hand" });
    // Paystubs.
    const file = new File(["Gross Pay 4,000.00"], "stub.pdf", { type: "application/pdf" });
    await fireEvent.change(screen.getByLabelText("Add paystubs"), { target: { files: [file] } });
    await vi.waitFor(() => expect(calls.find(([c]) => c === "add_paystub")?.[1]).toMatchObject({ name: "stub.pdf" }));
    expect(await screen.findByText("Acme Corp")).toBeTruthy();
    // Opening it shows the paycheck line by line, adding up to net pay.
    await fireEvent.click(screen.getByText("Acme Corp"));
    const stub = await screen.findByTestId("paystub-lines");
    expect(stub.textContent).toMatch(/Gross pay\$4,000\.00/);
    expect(stub.textContent).toMatch(/Social Security tax-\$248\.00/);
    expect(stub.textContent).toMatch(/Net pay\$2,664\.00/);
  });
});

describe("pay step with pay found", () => {
  it("still lists other deposits, payroll first, and leaves out 529 withdrawals", async () => {
    const t = (id: number, payee: string, amountCents: number) => ({ id, day: "2026-11-27", payee, memo: "", amountCents, category: null, account: "Fidelity Joint brokerage 1464", note: "", tags: [], splits: [] });
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "recurring") return [{ payee: "ACME PAYROLL", cadence: "every two weeks", typicalCents: 200000, timesSeen: 10, lastSeen: "2026-11-20", nextExpected: "2026-12-04", yearlyCents: 5200000, side: "personal", account: "Checking", accountKind: "checking", pay: true }];
      if (cmd === "onboarding") return { payNames: {}, paySources: [] };
      if (cmd === "all_transactions") return [t(1, "Deposit Vgi 529 Ach Deposit", 4800000), t(2, "Big Gift", 900000), t(3, "Deposit Microsoft Edipayment", 744018), t(4, "Deposit Microsoft Edipayment", 963796)];
      if (cmd === "accounts") return [{ id: 1, name: "Fidelity Joint brokerage 1464", kind: "investment" }, { id: 2, name: "Checking", kind: "checking" }];
      return [];
    });
    render(SetupPay, { invoke });
    expect(await screen.findByText("Other money that came in over the last year")).toBeTruthy();
    expect(screen.getByText("Looks like pay")).toBeTruthy();
    const pays = screen.getAllByRole("button", { name: / is pay$/ }).map((b) => b.getAttribute("aria-label"));
    expect(pays[0]).toMatch(/Microsoft/);
    expect(pays.some((p) => /Vgi/i.test(p ?? ""))).toBe(false);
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

describe("transfers step", () => {
  it("lists only money moved between your own accounts", async () => {
    render(SetupTransfers, { invoke: async () => recurring });
    expect(await screen.findByText("Vanguard")).toBeTruthy();
    expect(screen.getAllByText("$1,200")).toHaveLength(2);
    expect(screen.getByText("Saving")).toBeTruthy();
    expect(screen.queryByText("PG&E")).toBeNull();
  });
});

describe("bills and spending step", () => {
  it("lists bills, then merchants with cleaned names, sends mortgages home, counts honestly and files a category for a whole merchant", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const t = (id: number, payee: string, amountCents: number, category: string | null) => ({ id, day: "2026-11-01", payee, memo: "", amountCents, category, account: "A", note: "", tags: [], splits: [] });
    const lines = [
      t(1, "Paypal *Netflix.com 402-935-7733 Ca Authid:204472vcc", -1549, "Subscriptions"),
      t(2, "Paypal *Netflix.com 402-935-7733 Ca Authid:655093vcc", -1549, "Subscriptions"),
      t(3, "Safeway #3006 Issaquah Wa Authid:730748vcc", -5000, null),
      t(4, "SAFEWAY #3006 ISSAQUAH WA AUTHID:111", -2500, "Groceries"),
      t(5, "Carrington Mortgage Ser P ******4350", -460500, "Mortgage"),
      t(6, "ALLY SAVINGS", -120000, "Transfer"),
      t(7, "ACME PAYROLL", 300000, "Paycheck"),
    ];
    const rec2 = [
      { ...rec("Paypal *Netflix.com 402-935-7733 Ca Authid:204472vcc", -1549, -18588, "Subscriptions") },
      { ...rec("Debit Liberty Mutual Ins Prem", -15880, -190560) },
      { ...rec("Carrington Mortgage Ser P ******4350", -460500, -5526000, "Mortgage") },
    ];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "recurring") return rec2;
      if (cmd === "all_transactions") return lines;
      if (cmd === "category_choices") return ["Groceries", "Insurance", "Mortgage", "Subscriptions"];
      if (cmd === "set_lines_category") return 2;
      if (cmd === "recurring_lines") return [{ id: 8 }, { id: 9 }];
      throw new Error(cmd);
    });
    render(SetupSpending, { invoke, onnavigate: vi.fn() });
    expect(await screen.findByText("Liberty Mutual insurance")).toBeTruthy();
    // Safeway lines with different auth codes are one merchant; Netflix is a bill, not listed twice.
    expect(await screen.findByText("Safeway")).toBeTruthy();
    expect(screen.getAllByText("Netflix")).toHaveLength(1);
    expect(screen.getByText(/Carrington.*go(es)? to the home step/)).toBeTruthy();
    // 4 of the 5 spending lines have a category: honest, not "100%".
    expect(screen.getByText("80%")).toBeTruthy();
    expect(screen.getByText(/1 transaction has no category yet/)).toBeTruthy();
    // No category yet: Golden's guess shows, and picking one files the merchant's lines.
    // No "Insurance?" pseudo-option: the guess is the chosen value, marked Suggested.
    expect(pickedCategory("Category for Liberty Mutual insurance")).toBe("Insurance");
    expect(pickerField("Category for Liberty Mutual insurance").hasAttribute("data-suggested")).toBe(true);
    expect(pickerField("Category for Netflix").hasAttribute("data-suggested")).toBe(false);
    await fireEvent.click(screen.getByTestId("keep-suggestions"));
    await waitFor(() => expect(calls).toContainEqual(["set_lines_category", { ids: [8, 9], category: "Insurance" }]));
    expect(await screen.findByText(/Kept \d+ suggestions?/)).toBeTruthy();
    await pickCategory("Category for Safeway", "Groceries");
    expect(calls).toContainEqual(["set_lines_category", { ids: [3, 4], category: "Groceries" }]);
    expect(await screen.findByText(/Safeway: 2 lines filed under Groceries/)).toBeTruthy();
    expect(screen.queryByText(/cut|cancel/i)).toBeNull();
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

describe("where pay lands", () => {
  it("counts a cash brokerage account but never a 401(k), IRA or HSA", () => {
    expect(payLandsIn("Fidelity Joint brokerage 1464", "investment")).toBe(true);
    expect(payLandsIn("Chase checking", "checking")).toBe(true);
    expect(payLandsIn("Fidelity HSA 2356", "investment")).toBe(false);
    expect(payLandsIn("Roth IRA", "investment")).toBe(false);
    expect(payLandsIn("Fidelity 401k", "retirement")).toBe(false);
    expect(payLandsIn("Visa", "credit")).toBe(false);
    expect(looksLikeInvesting("DIVIDEND RECEIVED VTI")).toBe(true);
    expect(looksLikeInvesting("Deposit Microsoft Edipayment")).toBe(false);
    expect(looksLikeInvesting("Deposit Vgi 529 Ach Deposit")).toBe(true);
    expect(looksLikePayroll("Deposit Microsoft Edipayment")).toBe(true);
    expect(looksLikePayroll("Deposit Vgi 529 Ach Deposit")).toBe(false);
  });
});
