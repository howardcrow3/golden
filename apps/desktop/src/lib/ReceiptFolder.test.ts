import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import ReceiptFolder from "./ReceiptFolder.svelte";

afterEach(cleanup);

describe("ReceiptFolder", () => {
  it("starts watching a folder and reports what it filed and matched", async () => {
    const onchange = vi.fn();
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "receipt_folder") return null;
      if (cmd === "watch_receipts") return { added: 3, matched: 2, skipped: ["huge.pdf (over 25 MB)"], more: false };
    });
    render(ReceiptFolder, { invoke, onchange });
    await fireEvent.input(await screen.findByLabelText("Receipts folder"), { target: { value: " /Users/me/Receipts " } });
    await fireEvent.click(screen.getByRole("button", { name: "Watch this folder" }));
    expect(invoke).toHaveBeenCalledWith("watch_receipts", { path: " /Users/me/Receipts " });
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Filed 3 receipts and matched 2 to their charges.");
    expect(status.textContent).toContain("huge.pdf (over 25 MB)");
    expect(screen.getByTestId("receipt-folder-path").textContent).toBe("/Users/me/Receipts");
    expect(onchange).toHaveBeenCalled();
  });

  it("shows the watched folder and stops watching", async () => {
    const invoke = vi.fn(async (cmd: string) =>
      cmd === "receipt_folder" ? { path: "/r", lastScan: "2026-12-13", lastAdded: 1, lastMatched: 1 } : null,
    );
    render(ReceiptFolder, { invoke });
    expect((await screen.findByText(/Last looked 2026-12-13/)).textContent).toContain("1 new, 1 matched");
    await fireEvent.click(screen.getByRole("button", { name: "Stop watching" }));
    expect(invoke).toHaveBeenCalledWith("stop_watching_receipts");
    expect((await screen.findByRole("status")).textContent).toContain("Stopped");
  });

  it("shows the app's reason when a folder is refused", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "receipt_folder") return null;
      throw "That folder doesn't exist.";
    });
    render(ReceiptFolder, { invoke });
    await fireEvent.input(await screen.findByLabelText("Receipts folder"), { target: { value: "/nope" } });
    await fireEvent.click(screen.getByRole("button", { name: "Watch this folder" }));
    expect((await screen.findByRole("alert")).textContent).toContain("doesn't exist");
  });
});
