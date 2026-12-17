import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Backups, { scheduleLabel, sizeLabel, whenLabel } from "./Backups.svelte";
import type { BackupOverview } from "./api";

afterEach(cleanup);

const base: BackupOverview = {
  settings: { frequency: "weekly", weekday: 0, dayOfMonth: 1, hour: 2, minute: 0, folder: null, keep: 10 },
  status: { since: "2026-12-01T09:00:00", lastAttempt: null, lastSuccess: null, lastFile: null, lastBytes: null, lastError: null },
  folder: "/Users/h/Library/Application Support/com.highturtle.golden/Backups",
  defaultFolder: "/Users/h/Library/Application Support/com.highturtle.golden/Backups",
  nextRun: "2026-12-13T02:00:00",
  cloudService: null,
  backups: [],
};

function fake(over: Partial<BackupOverview> = {}, errors: Record<string, Error> = {}) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  let o: BackupOverview = { ...base, ...over };
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (errors[cmd]) throw errors[cmd];
    if (cmd === "backup_overview") return o;
    if (cmd === "set_backup_settings") return (o = { ...o, settings: args?.settings as BackupOverview["settings"] });
    if (cmd === "back_up_now")
      return (o = {
        ...o,
        status: { ...o.status, lastAttempt: "2026-12-09T15:00:00", lastSuccess: "2026-12-09T15:00:00", lastBytes: 2_500_000, lastError: null },
        backups: [{ path: "/b/golden-backup-2026-12-09-150000.db", name: "golden-backup-2026-12-09-150000.db", taken: "2026-12-09T15:00:00", bytes: 2_500_000 }],
      });
    if (cmd === "choose_backup_folder") return "/Volumes/External/Golden";
    return null;
  };
  return { invoke, calls };
}

/** The settings saves, newest last (the page also re-reads the overview after each change). */
const saves = (calls: { cmd: string; args?: Record<string, unknown> }[]) => calls.filter((c) => c.cmd === "set_backup_settings");

describe("Backups settings", () => {
  it("shows the default weekly schedule and that nothing has been backed up yet", async () => {
    const { invoke } = fake();
    render(Backups, { invoke });
    expect((await screen.findByTestId("backup-last")).textContent).toBe("Not backed up yet");
    expect(screen.getByTestId("backup-next").textContent).toContain("Dec 13");
    expect(screen.getByText("Every Sunday at 2:00 AM")).toBeTruthy();
    expect((screen.getByTestId("backup-frequency") as HTMLSelectElement).value).toBe("weekly");
    expect((screen.getByTestId("backup-keep") as HTMLInputElement).value).toBe("10");
    expect((screen.getByTestId("backup-time") as HTMLInputElement).value).toBe("02:00");
  });

  it("backs up now and shows when and that it worked", async () => {
    const { invoke, calls } = fake();
    render(Backups, { invoke });
    await fireEvent.click(await screen.findByTestId("backup-now"));
    expect(calls.some((c) => c.cmd === "back_up_now")).toBe(true);
    expect((await screen.findByTestId("backup-ok")).textContent).toBe("It worked.");
    expect(screen.getByTestId("backup-last").textContent).toContain("Dec 9");
    expect(screen.getByTestId("backup-last").textContent).toContain("2.4 MB");
    expect(screen.getByTestId("backup-list").textContent).toContain("Dec 9");
  });

  it("shows why the last backup failed", async () => {
    const { invoke } = fake({ status: { ...base.status, lastAttempt: "2026-12-06T02:00:00", lastError: "Couldn't open the backup folder /Volumes/X: not found" } });
    render(Backups, { invoke });
    const failed = await screen.findByTestId("backup-failed");
    expect(failed.textContent).toContain("didn't work");
    expect(failed.textContent).toContain("/Volumes/X");
    expect(failed.textContent).toContain("try again within the hour");
  });

  it("saves frequency, day, time and how many to keep", async () => {
    const { invoke, calls } = fake();
    render(Backups, { invoke });
    await fireEvent.change(await screen.findByTestId("backup-weekday"), { target: { value: "3" } });
    expect((saves(calls).at(-1)?.args?.settings as { weekday: number }).weekday).toBe(3);
    await fireEvent.change(screen.getByTestId("backup-time"), { target: { value: "23:30" } });
    expect(saves(calls).at(-1)?.args?.settings).toMatchObject({ hour: 23, minute: 30 });
    await fireEvent.change(screen.getByTestId("backup-keep"), { target: { value: "5" } });
    expect(saves(calls).at(-1)?.args?.settings).toMatchObject({ keep: 5 });
    await fireEvent.change(screen.getByTestId("backup-frequency"), { target: { value: "monthly" } });
    expect(saves(calls).at(-1)?.args?.settings).toMatchObject({ frequency: "monthly" });
    expect(await screen.findByTestId("backup-day")).toBeTruthy();
    expect(screen.queryByTestId("backup-weekday")).toBeNull();
    await fireEvent.change(screen.getByTestId("backup-frequency"), { target: { value: "off" } });
    expect(screen.queryByTestId("backup-time")).toBeNull();
  });

  it("chooses a folder and can go back to Golden's own", async () => {
    const { invoke, calls } = fake();
    render(Backups, { invoke });
    expect(screen.queryByTestId("backup-default")).toBeNull();
    await fireEvent.click(await screen.findByTestId("backup-choose"));
    await screen.findByTestId("backup-default");
    expect(saves(calls).at(-1)?.args?.settings).toMatchObject({ folder: "/Volumes/External/Golden" });
    await fireEvent.click(screen.getByTestId("backup-default"));
    expect(saves(calls).at(-1)?.args?.settings).toMatchObject({ folder: null });
  });

  it("warns that a cloud-synced folder ends Private mode", async () => {
    const { invoke } = fake({ cloudService: "Dropbox", folder: "/Users/h/Dropbox/Golden", settings: { ...base.settings, folder: "/Users/h/Dropbox/Golden" } });
    render(Backups, { invoke });
    const warn = await screen.findByTestId("backup-cloud");
    expect(warn.textContent).toContain("Dropbox");
    expect(warn.textContent).toContain("Private mode");
  });

  it("shows a refused setting's reason", async () => {
    const { invoke } = fake({}, { set_backup_settings: new Error("Keep between 1 and 100 backups.") });
    render(Backups, { invoke });
    await fireEvent.change(await screen.findByTestId("backup-keep"), { target: { value: "0" } });
    expect((await screen.findByTestId("backup-error")).textContent).toBe("Keep between 1 and 100 backups.");
  });
});

describe("Backups labels", () => {
  it("formats local times, sizes and schedules", () => {
    expect(whenLabel("2026-12-13T02:00:00")).toMatch(/Sun, Dec 13, 2026,? (at )?2:00\s?AM/);
    expect(whenLabel(null)).toBe("");
    expect(sizeLabel(512)).toBe("512 bytes");
    expect(sizeLabel(2048)).toBe("2 KB");
    expect(sizeLabel(3 * 1024 * 1024)).toBe("3.0 MB");
    const s = { frequency: "weekly", weekday: 3, dayOfMonth: 1, hour: 22, minute: 15 };
    expect(scheduleLabel(s)).toBe("Every Wednesday at 10:15 PM");
    expect(scheduleLabel({ ...s, frequency: "daily" })).toBe("Every day at 10:15 PM");
    expect(scheduleLabel({ ...s, frequency: "monthly", dayOfMonth: 15 })).toBe("On day 15 of every month at 10:15 PM");
    expect(scheduleLabel({ ...s, frequency: "off" })).toContain("Back up now");
  });
});
