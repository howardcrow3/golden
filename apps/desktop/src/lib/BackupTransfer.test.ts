import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import BackupTransfer from "./BackupTransfer.svelte";
import Backups from "./Backups.svelte";

afterEach(cleanup);

describe("Move to another computer (Settings > Backups)", () => {
  it("backs up everything and shows where the file went", async () => {
    const log: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) =>
      cmd === "export_backup" ? (log.push([cmd, args]), "/data/Exports/golden-backup-2026-11-16.json") : undefined;
    render(BackupTransfer, { invoke });
    await fireEvent.click(screen.getByRole("button", { name: "Back up everything to a file" }));
    expect((await screen.findByRole("status")).textContent).toBe("Backup saved to /data/Exports/golden-backup-2026-11-16.json");
    expect(log.some(([c]) => c === "export_backup")).toBe(true);
  });
  it("restores a backup file", async () => {
    const log: [string, Record<string, unknown> | undefined][] = [];
    const invoke = async (cmd: string, args?: Record<string, unknown>) =>
      cmd === "restore_backup"
        ? (log.push([cmd, args]), { accounts: 1, added: 3, skippedDuplicates: 1, settingsRestored: ["budgets", "user_rules"] })
        : undefined;
    render(BackupTransfer, { invoke });
    const file = new File(['{"app":"Golden","backupVersion":1}'], "golden-backup.json", { type: "application/json" });
    await fireEvent.change(screen.getByLabelText("Backup file"), { target: { files: [file] } });
    expect((await screen.findByRole("status")).textContent).toBe("Restored 3 transactions (1 were already here) and your budgets, category rules.");
    expect((log.find(([c]) => c === "restore_backup")![1] as { bytes: number[] }).bytes.length).toBeGreaterThan(10);
  });
  it("says how many documents came back and who couldn't be matched", async () => {
    const invoke = async (cmd: string, args?: Record<string, unknown>) =>
      cmd === "restore_backup"
        ? { accounts: 1, added: 0, skippedDuplicates: 3, skippedClosed: 0, settingsRestored: [], documentsRestored: 2, unmatchedPeople: ["Ana", "Ben"] }
        : undefined;
    render(BackupTransfer, { invoke });
    const file = new File(['{"app":"Golden","backupVersion":1}'], "golden-backup.json", { type: "application/json" });
    await fireEvent.change(screen.getByLabelText("Backup file"), { target: { files: [file] } });
    expect((await screen.findByRole("status")).textContent).toBe(
      "Restored 0 transactions (3 were already here). 2 documents added to the vault. " +
        "No one in this household matches Ana and Ben from the backup, so what they owned was restored as joint.",
    );
  });
  it("shows the app's reason when a backup is refused", async () => {
    const invoke = async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "restore_backup") throw "That file isn't a Golden backup.";
      return undefined;
    };
    render(BackupTransfer, { invoke });
    const file = new File(["nope"], "x.json");
    await fireEvent.change(screen.getByLabelText("Backup file"), { target: { files: [file] } });
    expect((await screen.findByRole("alert")).textContent).toMatch(/isn't a Golden backup/);
  });
  it("is part of the Backups settings page", async () => {
    render(Backups, { invoke: async () => { throw "no backups yet"; } });
    expect(await screen.findByRole("heading", { name: "Move to another computer" })).toBeTruthy();
    expect(screen.getByLabelText("Backup file")).toBeTruthy();
  });
});
