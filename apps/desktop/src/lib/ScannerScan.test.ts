import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import ScannerScan from "./ScannerScan.svelte";

afterEach(cleanup);

const brother = { id: "escl:http://192.168.1.20/eSCL", name: "Brother MFC-L2750DW", connection: "Network", feeder: true, duplex: true, glass: true };
const epson = { id: "wia:{X}\\0001", name: "Epson Perfection V39", connection: "This computer", feeder: false, duplex: false, glass: true };
const filed = [
  { original: "Scan part 1.pdf", name: "2026-11-14 Puget Sound Energy Electric bill 5678.pdf", kind: "Bill", filedAs: "Bills/x.pdf", documentId: 1, imported: null, duplicate: false, note: null, pages: "pages 1-2 of 3" },
  { original: "Scan part 2.pdf", name: "2026-11-09 Verizon Phone bill 0042.pdf", kind: "Bill", filedAs: "Bills/y.pdf", documentId: 2, imported: null, duplicate: false, note: null, pages: "page 3 of 3" },
];

function setup(opts: { found?: unknown[]; remembered?: unknown; scanError?: string; stopped?: string | null } = {}) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "list_scanners") return opts.found ?? [brother, epson];
    if (cmd === "scanner_choice") return opts.remembered ? JSON.stringify(opts.remembered) : null;
    if (cmd === "scan_with_scanner") {
      if (opts.scanError) throw new Error(opts.scanError);
      return { filed, pages: 3, stopped: opts.stopped ?? null };
    }
    return undefined;
  });
  const onfiled = vi.fn();
  render(ScannerScan, { invoke, onfiled });
  return { calls, onfiled };
}

describe("ScannerScan", () => {
  it("finds scanners, lets one be picked, and scans the whole stack from the feeder", async () => {
    const { calls, onfiled } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Find scanners" }));
    const pick = (await screen.findByLabelText("Scanner")) as HTMLSelectElement;
    expect(Array.from(pick.options).map((o) => o.textContent)).toEqual(["Brother MFC-L2750DW (Network)", "Epson Perfection V39 (This computer)"]);
    await fireEvent.click(screen.getByLabelText("Both sides"));
    await fireEvent.click(screen.getByRole("button", { name: "Scan" }));
    await waitFor(() => expect(onfiled).toHaveBeenCalledWith(filed, null));
    const [, args] = calls.find(([c]) => c === "scan_with_scanner")!;
    expect((args!.scanner as { id: string }).id).toBe(brother.id);
    expect(args!.options).toEqual({ source: "auto", duplex: true, color: true, dpi: 300 });
    expect(String(args!.stamp)).toMatch(/^\d{4}-\d\d-\d\d \d{4}$/);
  });

  it("offers only what the chosen scanner can do", async () => {
    setup();
    await fireEvent.click(screen.getByRole("button", { name: "Find scanners" }));
    const pick = (await screen.findByLabelText("Scanner")) as HTMLSelectElement;
    expect(screen.getByLabelText("Paper in")).toBeTruthy();
    await fireEvent.change(pick, { target: { value: epson.id } });
    await waitFor(() => expect(screen.queryByLabelText("Paper in")).toBeNull());
    expect(screen.queryByLabelText("Both sides")).toBeNull();
  });

  it("starts with the scanner used last time, without looking", async () => {
    const { calls } = setup({ remembered: { scanner: epson, options: { source: "glass", duplex: false, color: false, dpi: 300 } } });
    const pick = (await screen.findByLabelText("Scanner")) as HTMLSelectElement;
    expect(pick.value).toBe(epson.id);
    expect((screen.getByLabelText("Colour") as HTMLInputElement).checked).toBe(false);
    expect(calls.some(([c]) => c === "list_scanners")).toBe(false);
  });

  it("says what to check when no scanner is found", async () => {
    setup({ found: [] });
    await fireEvent.click(screen.getByRole("button", { name: "Find scanners" }));
    expect((await screen.findByTestId("no-scanners")).textContent).toContain("same Wi-Fi");
  });

  it("shows scanner trouble and passes on an early stop", async () => {
    setup({ scanError: "There's no paper in the feeder." });
    await fireEvent.click(screen.getByRole("button", { name: "Find scanners" }));
    await screen.findByLabelText("Scanner");
    await fireEvent.click(screen.getByRole("button", { name: "Scan" }));
    expect((await screen.findByRole("alert")).textContent).toContain("no paper");
    cleanup();
    const { onfiled } = setup({ stopped: "The feeder jammed. Clear it, then scan the rest." });
    await fireEvent.click(screen.getByRole("button", { name: "Find scanners" }));
    await screen.findByLabelText("Scanner");
    await fireEvent.click(screen.getByRole("button", { name: "Scan" }));
    await waitFor(() => expect(onfiled).toHaveBeenCalledWith(filed, "The feeder jammed. Clear it, then scan the rest."));
  });
});
