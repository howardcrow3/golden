import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import ScanInbox from "./ScanInbox.svelte";

afterEach(cleanup);

const filed = (over: object) => ({
  original: "Scan 0001.jpg",
  name: "2026-11-14 Puget Sound Energy Electric bill 5678.jpg",
  kind: "Bill",
  filedAs: "Bills/Puget Sound Energy/2026/2026-11-14 Puget Sound Energy Electric bill 5678.jpg",
  documentId: 3,
  imported: null,
  duplicate: false,
  note: null,
  ...over,
});

function mock(inbox: unknown = { filed: [filed({})], failed: [["export.csv", "A CSV file doesn't say which account it's from."]], more: false }) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "library_folder") return "/Users/me/Documents/Golden";
    if (cmd === "inbox_folder") return "/Users/me/Documents/Golden/Inbox";
    if (cmd === "scan_inbox") return inbox;
    if (cmd === "list_scanners") return [{ id: "escl:http://10.0.0.2/eSCL", name: "Brother", connection: "Network", feeder: true, duplex: false, glass: false }];
    if (cmd === "scan_with_scanner") return { filed: [filed({}), filed({ name: "2026-11-09 Verizon Phone bill 0042.pdf" })], pages: 3, stopped: "The feeder jammed. Clear it, then scan the rest." };
    if (cmd === "set_library_folder") return (args as { path: string }).path || "/Users/me/Documents/Golden";
    if (cmd === "file_document")
      return [filed({
        original: "chase.pdf",
        name: "2026-10-31 Chase Checking 4821 statement.pdf",
        kind: "Bank statement",
        filedAs: "Statements/Chase Checking 4821/2026/2026-10-31 Chase Checking 4821 statement.pdf",
        imported: { account: "Chase Checking 4821", parsed: 3, added: 2, skippedDuplicates: 1, uncategorized: 0, totalCents: 0, periodEnd: "2026-10-31", filedAs: null },
      })];
    return undefined;
  });
  return { invoke, calls };
}

describe("ScanInbox", () => {
  it("shows the Golden folder and the Inbox to scan into", async () => {
    const { invoke } = mock();
    render(ScanInbox, { invoke });
    expect((await screen.findByTestId("golden-path")).textContent).toContain("/Users/me/Documents/Golden");
    expect((await screen.findByTestId("inbox-path")).textContent).toContain("Golden/Inbox");
  });

  it("files what's in the Inbox and says what couldn't be filed", async () => {
    const { invoke } = mock();
    const onchange = vi.fn();
    render(ScanInbox, { invoke, onchange });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    const row = await screen.findByTestId("filed-row");
    expect((row).textContent).toContain("2026-11-14 Puget Sound Energy Electric bill 5678.jpg");
    expect((row).textContent).toContain("Filed as Bills/Puget Sound Energy/2026/");
    expect((screen.getByTestId("failed-row")).textContent).toContain("which account");
    expect(onchange).toHaveBeenCalled();
  });

  it("says when the Inbox is empty", async () => {
    const { invoke } = mock({ filed: [], failed: [], more: false });
    render(ScanInbox, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    expect(await screen.findByText("Nothing new in the Inbox.")).toBeTruthy();
  });

  it("files downloaded files and shows the transactions they brought in", async () => {
    const { invoke, calls } = mock();
    render(ScanInbox, { invoke });
    const input = screen.getByLabelText("Scanned or downloaded files") as HTMLInputElement;
    const file = new File([new Uint8Array([37, 80, 68, 70])], "chase.pdf", { type: "application/pdf" });
    await fireEvent.change(input, { target: { files: [file] } });
    const row = await screen.findByTestId("filed-row");
    expect((row).textContent).toContain("2 new transactions in Chase Checking 4821, 1 already in Golden");
    expect(calls.find(([c]) => c === "file_document")?.[1]).toMatchObject({ name: "chase.pdf" });
  });

  it("says a file that was filed before added nothing", async () => {
    const { invoke } = mock({ filed: [filed({ duplicate: true })], failed: [], more: false });
    render(ScanInbox, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    expect((await screen.findByTestId("filed-row")).textContent).toContain("Already filed, so nothing was added.");
  });

  it("changes the Golden folder", async () => {
    const { invoke, calls } = mock();
    render(ScanInbox, { invoke });
    await screen.findByTestId("golden-path");
    await fireEvent.click(screen.getByRole("button", { name: "Change" }));
    const box = screen.getByLabelText("Golden folder location") as HTMLInputElement;
    await fireEvent.input(box, { target: { value: "/Volumes/Docs/Golden" } });
    await fireEvent.click(screen.getByRole("button", { name: "Use this folder" }));
    await waitFor(() => expect((screen.getByTestId("golden-path")).textContent).toContain("/Volumes/Docs/Golden"));
    expect(calls.some(([c, a]) => c === "set_library_folder" && (a as { path: string }).path === "/Volumes/Docs/Golden")).toBe(true);
  });

  it("opens the scanner app and the Inbox", async () => {
    const { invoke, calls } = mock();
    render(ScanInbox, { invoke });
    await screen.findByTestId("inbox-path");
    await fireEvent.click(screen.getByRole("button", { name: "Open scanner app" }));
    await fireEvent.click(screen.getByRole("button", { name: "Open Inbox folder" }));
    await waitFor(() => expect(calls.some(([c, a]) => c === "open_golden_folder" && (a as { which: string }).which === "inbox")).toBe(true));
    expect(calls.some(([c]) => c === "open_scanner_app")).toBe(true);
  });

  it("lists each document cut out of a stack scan with its pages", async () => {
    const { invoke } = mock({
      filed: [
        filed({ original: "Feeder part 1.pdf", pages: "pages 1-2 of 4" }),
        filed({ original: "Feeder part 2.pdf", name: "2026-11-09 Verizon Phone bill 0042.pdf", pages: "page 3 of 4" }),
      ],
      failed: [],
      more: false,
    });
    render(ScanInbox, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Check Inbox now" }));
    await waitFor(() => expect(screen.getAllByTestId("filed-row").length).toBe(2));
    const rows = screen.getAllByTestId("filed-row");
    expect(rows[0].textContent).toContain("pages 1-2 of 4 of Feeder");
    expect(rows[1].textContent).toContain("Verizon");
  });
  it("lists what a scanner run filed and says when the feeder stopped early", async () => {
    const { invoke } = mock();
    render(ScanInbox, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Find scanners" }));
    await screen.findByLabelText("Scanner");
    await fireEvent.click(screen.getByRole("button", { name: "Scan" }));
    await waitFor(() => expect(screen.getAllByTestId("filed-row").length).toBe(2));
    expect(screen.getByText(/The pages before it were filed/)).toBeTruthy();
  });
});
