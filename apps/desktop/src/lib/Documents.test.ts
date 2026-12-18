import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Documents from "./Documents.svelte";
import { takeFamilyPeople } from "./familyPrefill";

afterEach(cleanup);

const w2 = { id: 1, name: "w2.pdf", kind: "W-2", year: 2025, added: "2026-11-22", size: 2048, fields: [{ label: "Wages", cents: 8_500_000 }] };

const filed = (over: object = {}) => ({
  original: "chase.pdf",
  name: "2026-10-31 Chase Checking 4821 statement.pdf",
  kind: "Bank statement",
  filedAs: "Statements/Chase Checking 4821/2026/2026-10-31 Chase Checking 4821 statement.pdf",
  documentId: 3,
  imported: { account: "Chase Checking 4821", parsed: 3, added: 2, skippedDuplicates: 1, uncategorized: 0, totalCents: 0, periodEnd: "2026-10-31", filedAs: null, reconciled: null },
  duplicate: false,
  note: null,
  ...over,
});

const entry = (over: object = {}) => ({
  at: "2026-12-16 09:15",
  source: "Downloads",
  original: "bill.pdf",
  name: "2026-11-14 Puget Sound Energy Electric bill 5678.pdf",
  kind: "Bill",
  filedAs: "Bills/Puget Sound Energy/2026/2026-11-14 Puget Sound Energy Electric bill 5678.pdf",
  account: null,
  added: 0,
  already: 0,
  duplicate: false,
  note: null,
  error: null,
  ...over,
});

function mock(initial: unknown[] = [], opts: { log?: unknown[]; watched?: unknown[]; inbox?: unknown; importFile?: unknown; tip?: boolean; fileDocument?: unknown[] } = {}) {
  let tip = opts.tip ?? false;
  let docs = [...initial];
  let log = [...(opts.log ?? [])];
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    switch (cmd) {
      case "vault_list":
        return docs;
      case "vault_delete":
        docs = [];
        return undefined;
      case "vault_export":
        return "/Exports/vault-1-w2.pdf";
      case "vault_read_again":
        docs = docs.map((d) => ({ ...(d as object), hasText: true }));
        return 1;
      case "filing_log":
        return log;
      case "clear_filing_log":
        log = [];
        return undefined;
      case "undo_statement_import":
        log = log.map((e) => {
          const c = (e as { changes?: { id: string } }).changes;
          return c && c.id === args!.id ? { ...(e as object), changes: { ...c, undone: true } } : e;
        });
        return true;
      case "fix_filed_document": {
        const fix = args!.fix as { company?: string };
        if (!fix.company && !(args!.fix as { date?: string }).date) throw new Error("Enter what to change.");
        log = log.map((e) => {
          const x = e as { filedAs: string; name: string };
          if (x.filedAs !== args!.filedAs) return e;
          const name = `2026 January 31 ${fix.company} Brokerage 2300.pdf`;
          return { ...x, name, filedAs: `Statements/${fix.company}/${name}`, note: `Fixed by you. Golden will file this account's statements as ${fix.company} from now on.` };
        });
        return log[0];
      }
      case "inbox_folder":
        return "/Users/me/Documents/Golden/Inbox";
      case "watched_folders":
        return opts.watched ?? [];
      case "scan_inbox":
        return opts.inbox ?? { filed: [], failed: [], more: false };
      case "watch_tip_due":
        return tip;
      case "watch_tip_shown":
        tip = false;
        return undefined;
      case "file_document":
        if (opts.fileDocument) return opts.fileDocument;
        docs = [w2];
        log = [entry({ source: "Added", original: args!.name, kind: "Bank statement", account: "Chase Checking 4821", added: 2, already: 1 }), ...log];
        return [filed({ original: args!.name })];
      case "csv_preview":
        return { headers: ["a", "b"], rows: [["1", "2"]], guess: { date: null, description: null, amount: null, debit: null, credit: null } };
      case "import_file":
        if (opts.importFile instanceof Error) throw opts.importFile;
        return opts.importFile ?? { account: "Checking", parsed: 3, added: 2, skippedDuplicates: 1, uncategorized: 1, totalCents: -1234, periodEnd: "2026-10-31", filedAs: "Statements/Checking/2026/oct.csv" };
      default:
        return undefined;
    }
  });
  return { invoke, calls };
}

describe("Documents", () => {
  it("shows an empty vault and an empty Recent", async () => {
    render(Documents, { invoke: mock().invoke });
    await waitFor(() => screen.getByTestId("docs-empty"));
    expect(screen.getByTestId("docs-empty").textContent).toContain("No documents yet");
    expect(screen.getByTestId("recent-empty")).toBeTruthy();
  });

  it("files dropped or chosen files and lists them in Recent", async () => {
    const { invoke, calls } = mock();
    render(Documents, { invoke });
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["abc"], "chase.pdf")] } });
    await waitFor(() => screen.getByTestId("doc-row"));
    expect(screen.getByTestId("add-note").textContent).toContain("Filed 1 document");
    expect((calls.find(([c]) => c === "file_document")![1] as { bytes: number[] }).bytes).toEqual([97, 98, 99]);
    const row = await screen.findByTestId("recent-row");
    expect(row.textContent).toContain("Added");
    expect(row.textContent).toContain("2 new transactions in Chase Checking 4821, 1 already in Golden");
    expect(screen.getByTestId("doc-row").textContent).toContain("Wages: $85,000.00");
  });

  it("files a dropped file", async () => {
    const { invoke, calls } = mock();
    render(Documents, { invoke });
    await fireEvent.drop(screen.getByTestId("dropzone"), { dataTransfer: { files: [new File(["x"], "bill.pdf")] } });
    await waitFor(() => expect(calls.some(([c]) => c === "file_document")).toBe(true));
  });

  it("sends CSV files to the chosen account and shows the balance check", async () => {
    const { invoke, calls } = mock([], {
      importFile: { account: "Jar", parsed: 1, added: 1, skippedDuplicates: 0, uncategorized: 1, totalCents: -1234, periodEnd: null, filedAs: null, statementBalanceCents: 400000, balanceAfterCents: 350000, reconciled: false, differenceCents: 50000 },
    });
    render(Documents, { invoke });
    await fireEvent.input(screen.getByLabelText("Account name"), { target: { value: "Jar" } });
    await fireEvent.change(screen.getByLabelText("Account type"), { target: { value: "savings" } });
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["Date,Amount\n"], "oct.csv")] } });
    const report = await screen.findByTestId("report");
    expect(report.textContent).toMatch(/1 need a category/);
    expect(screen.getByTestId("recon").textContent).toMatch(/off by \$500\.00/);
    expect(calls.find(([c]) => c === "import_file")![1]).toMatchObject({ name: "oct.csv", account: "Jar", kind: "savings" });
    expect(calls.some(([c]) => c === "file_document")).toBe(false);
  });

  it("asks to match the columns of a CSV it doesn't recognise", async () => {
    render(Documents, { invoke: mock([], { importFile: new Error("could not find a date column") }).invoke });
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["a,b\n1,2\n"], "odd.csv")] } });
    expect(await screen.findByTestId("column-mapper")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows what the Inbox and watched folders filed, and failures, newest first", async () => {
    const { invoke } = mock([], {
      log: [entry(), entry({ source: "Inbox", original: "export.csv", name: "", kind: "", filedAs: null, error: "A CSV file doesn't say which account it's from." }), entry({ duplicate: true })],
      watched: [{ path: "/Users/me/Downloads", mode: "copy", onlyFinancial: true, paused: false, account: "", kind: "checking", lastScan: null, lastFiled: 0 }],
    });
    const onsettings = vi.fn();
    render(Documents, { invoke, onsettings });
    const rows = await screen.findAllByTestId("recent-row");
    expect(rows).toHaveLength(3);
    expect(rows[0].textContent).toContain("Bills/Puget Sound Energy/2026/");
    expect(rows[0].textContent).toContain("Downloads");
    expect(rows[1].textContent).toContain("Couldn't be filed: A CSV file");
    expect(rows[2].textContent).toContain("Already filed");
    await waitFor(() => expect(screen.getByTestId("sources").textContent).toContain("Inbox, Downloads"));
    await fireEvent.click(screen.getByRole("button", { name: "Folder settings" }));
    expect(onsettings).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Clear this list" }));
    await screen.findByTestId("recent-empty");
  });

  it("groups the documents cut out of one file under it, with links that open each file", async () => {
    const part = (n: number, pages: string, name: string) =>
      entry({
        source: "Added",
        original: "Statement01312026.pdf",
        name,
        kind: "Brokerage statement",
        filedAs: `Statements/Fidelity/${name}`,
        path: `/Users/me/Documents/Golden/Statements/Fidelity/${name}`,
        splitFrom: "Statement01312026.pdf",
        splitCount: 2,
        pages,
        at: "2026-12-16 13:47",
      });
    const { invoke, calls } = mock([], {
      log: [part(2, "pages 15-21 of 21", "2026 January 31 Fidelity Brokerage 2388.pdf"), part(1, "pages 1-14 of 21", "2026 January 31 Fidelity Brokerage 1094.pdf"), entry()],
    });
    render(Documents, { invoke });
    const group = await screen.findByTestId("split-group");
    expect(screen.getByTestId("split-summary").textContent).toMatch(/^Split Statement01312026.pdf into 2 documents\. Each is stored as its own file/);
    const links = Array.from(group.querySelectorAll("[data-testid=open-doc]")).map((b) => b.textContent);
    expect(links).toEqual(["2026 January 31 Fidelity Brokerage 1094.pdf", "2026 January 31 Fidelity Brokerage 2388.pdf"]);
    expect(group.textContent).toContain("/Users/me/Documents/Golden/Statements/Fidelity/2026 January 31 Fidelity Brokerage 1094.pdf");
    expect(group.textContent).toContain("pages 1-14 of 21");
    await fireEvent.click(screen.getAllByTestId("open-doc")[0]);
    expect(calls.find(([c]) => c === "open_filed_document")![1]).toEqual({ path: "Statements/Fidelity/2026 January 31 Fidelity Brokerage 1094.pdf" });
    expect(screen.getAllByTestId("recent-row")).toHaveLength(3);
  });

  it("says when an added file was split into several", async () => {
    const part = { ...filed(), original: "Statement01312026.pdf", splitFrom: "Statement01312026.pdf", splitCount: 2 };
    render(Documents, { invoke: mock([], { fileDocument: [part, part] }).invoke });
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["%PDF"], "Statement01312026.pdf")] } });
    expect((await screen.findByTestId("add-note")).textContent).toBe(
      "Filed 2 documents. Statement01312026.pdf held 2 statements or forms, so Golden split it into 2 separate files. See Just added below.",
    );
  });

  it("after the first statement comes in, offers once to watch a folder", async () => {
    const onsettings = vi.fn();
    const { invoke, calls } = mock([], { tip: true });
    render(Documents, { invoke, onsettings });
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["%PDF"], "chase.pdf")] } });
    expect(await screen.findByTestId("watch-tip")).toBeTruthy();
    expect(calls.some(([c]) => c === "watch_tip_shown")).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Watch a folder" }));
    expect(onsettings).toHaveBeenCalled();
    expect(screen.queryByTestId("watch-tip")).toBeNull();
    // Never again.
    await fireEvent.change(screen.getByLabelText("Document files"), { target: { files: [new File(["%PDF"], "chase2.pdf")] } });
    await screen.findByTestId("add-note");
    expect(screen.queryByTestId("watch-tip")).toBeNull();
  });

  it("says what an investment statement created and added, and undoes it", async () => {
    const changes = {
      id: "abc",
      institution: "Fidelity",
      periodEnd: "2026-01-31",
      accounts: [
        { accountId: 1, name: "Fidelity Joint brokerage 2300", kind: "Joint brokerage", last4: "2300", created: true, owner: "Joint", valueCents: 24_980_159, valueDay: "2026-01-31", holdings: 5, read: 13, added: 11, duplicates: 2, problem: null },
      ],
      people: [{ name: "Jordan Sample", role: "beneficiary", accounts: ["Fidelity Joint brokerage 2300"] }],
    };
    const { invoke, calls } = mock([], { log: [entry({ kind: "Brokerage statement", name: "2026 January 31 Fidelity Joint brokerage 2300.pdf", changes })] });
    const onfamily = vi.fn();
    render(Documents, { invoke, onfamily });
    const row = await screen.findByTestId("account-change");
    expect(row.textContent).toContain("New account: Fidelity Joint brokerage 2300 (Joint)");
    expect(row.textContent).toContain("value $249,801.59 on January 31, 2026");
    expect(row.textContent).toContain("13 transactions read: 11 new, 2 already in Golden, not counted again");
    expect(screen.getByTestId("person-suggestion").textContent).toContain("Jordan Sample is named as beneficiary");
    await fireEvent.click(screen.getByTestId("add-to-family"));
    expect(onfamily).toHaveBeenCalled();
    expect(takeFamilyPeople().map((p) => p.name)).toEqual(["Jordan Sample"]);
    await fireEvent.click(screen.getByTestId("undo-import"));
    await fireEvent.click(await screen.findByTestId("undo-confirm"));
    await screen.findByTestId("changes-undone");
    expect(calls).toContainEqual(["undo_statement_import", { id: "abc" }]);
  });

  it("fixes a wrongly named statement and files it again", async () => {
    const wrong = entry({ kind: "Brokerage statement", name: "2026 January 31 Wells Fargo Brokerage 2300.pdf", filedAs: "Statements/Wells Fargo/2026 January 31 Wells Fargo Brokerage 2300.pdf" });
    const { invoke, calls } = mock([], { log: [wrong] });
    render(Documents, { invoke });
    await fireEvent.click(await screen.findByTestId("fix-details"));
    // Nothing entered: says so, files nothing.
    await fireEvent.click(screen.getByTestId("fix-save"));
    expect((await screen.findByRole("alert")).textContent).toContain("Enter what to change.");
    await fireEvent.input(screen.getByLabelText("Company"), { target: { value: "Fidelity" } });
    await fireEvent.click(screen.getByTestId("fix-save"));
    await waitFor(() => expect(screen.queryByTestId("fix-form")).toBeNull());
    expect(calls).toContainEqual(["fix_filed_document", { filedAs: wrong.filedAs, fix: { company: "Fidelity", last4: "", date: "" } }]);
    expect(await screen.findByText(/file this account's statements as Fidelity/)).toBeTruthy();
    expect(screen.getByTestId("open-doc").textContent).toContain("Fidelity Brokerage 2300");
  });

  it("checks the Inbox now", async () => {
    render(Documents, { invoke: mock([], { inbox: { filed: [filed()], failed: [["x.csv", "no account"]], more: false } }).invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    expect((await screen.findByTestId("add-note")).textContent).toContain("Filed 1 from the Inbox; 1 couldn't be filed.");
  });

  it("says when the Inbox is empty", async () => {
    render(Documents, { invoke: mock().invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    expect(await screen.findByText("Nothing new in the Inbox.")).toBeTruthy();
  });

  it("offers to read unread files again and says how many it read", async () => {
    const { invoke, calls } = mock([{ ...w2, name: "scan.jpg", hasText: false, fields: [] }]);
    render(Documents, { invoke });
    await waitFor(() => screen.getByTestId("read-again"));
    await fireEvent.click(screen.getByTestId("read-again"));
    await waitFor(() => expect(screen.getByTestId("add-note").textContent).toContain("Read 1 more document"));
    expect(calls.some(([c]) => c === "vault_read_again")).toBe(true);
    await waitFor(() => expect(screen.queryByTestId("read-again")).toBeNull());
  });

  it("saves a copy and deletes", async () => {
    const { invoke } = mock([w2]);
    render(Documents, { invoke });
    await waitFor(() => screen.getByTestId("doc-row"));
    await fireEvent.click(screen.getByText("Export a copy"));
    await waitFor(() => expect(screen.getByTestId("add-note").textContent).toContain("/Exports/vault-1-w2.pdf"));
    await fireEvent.click(screen.getByLabelText("Delete w2.pdf"));
    await waitFor(() => expect(screen.queryByTestId("doc-row")).toBeNull());
  });

  it("searches as you type", async () => {
    const calls: unknown[] = [];
    const invoke = vi.fn(async (cmd: string, args?: unknown) => {
      if (cmd === "vault_list") {
        calls.push(args);
        return [];
      }
      return null;
    });
    render(Documents, { invoke });
    await fireEvent.input(screen.getByLabelText("Search documents"), { target: { value: "roof" } });
    await waitFor(() => expect(calls).toContainEqual({ query: "roof" }));
    expect(screen.getByTestId("docs-empty").textContent).toContain("Nothing matches");
  });

  it("says when a file had no readable text", async () => {
    const scan = { ...w2, id: 2, name: "scan.jpg", kind: "Other", year: null, fields: [], hasText: false };
    render(Documents, { invoke: mock([scan]).invoke });
    await waitFor(() => screen.getByTestId("doc-unread"));
    expect(screen.getByTestId("doc-unread").textContent).toContain("Couldn't read any text");
  });
});
