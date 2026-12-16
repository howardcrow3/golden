import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import Folders from "./Folders.svelte";
import type { WatchedFolder } from "./api";

afterEach(cleanup);

function fake(start: WatchedFolder[] = []) {
  let list = [...start];
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = async (c: string, a?: Record<string, unknown>) => {
    calls.push([c, a]);
    switch (c) {
      case "library_folder":
        return "/Users/me/Documents/Golden";
      case "inbox_folder":
        return "/Users/me/Documents/Golden/Inbox";
      case "downloads_folder":
        return "/Users/me/Downloads";
      case "watched_folders":
        return list;
      case "add_watched_folder":
        list = [...list, { path: a!.path as string, mode: a!.mode as "copy", onlyFinancial: a!.onlyFinancial as boolean, paused: false, account: "", kind: "checking", lastScan: null, lastFiled: 0 }];
        return list;
      case "update_watched_folder": {
        const f = a!.folder as WatchedFolder;
        list = list.map((w) => (w.path === f.path ? f : w));
        return list;
      }
      case "remove_watched_folder":
        list = list.filter((w) => w.path !== a!.path);
        return list;
      case "scan_watched_folders":
        return [{ path: "/Users/me/Downloads", filed: [{ duplicate: false }, { duplicate: true }], failed: [], more: false }];
      case "choose_watch_folder":
        return "/Users/me/Desktop/Bank";
      default:
        return null;
    }
  };
  return { invoke, calls, list: () => list };
}

const dl: WatchedFolder = { path: "/Users/me/Downloads", mode: "copy", onlyFinancial: true, paused: false, account: "", kind: "checking", lastScan: "2026-12-16 09:15", lastFiled: 2 };

describe("Folders settings", () => {
  it("shows the Golden folder and Inbox, and suggests watching Downloads", async () => {
    const f = fake();
    render(Folders, { invoke: f.invoke });
    expect((await screen.findByTestId("golden-path")).textContent).toBe("/Users/me/Documents/Golden");
    expect(screen.getByTestId("inbox-path").textContent).toMatch(/Inbox$/);
    await fireEvent.click(await screen.findByRole("button", { name: "Watch Downloads" }));
    await waitFor(() => expect(screen.getAllByTestId("watched-row")).toHaveLength(1));
    expect(f.calls.find(([c]) => c === "add_watched_folder")?.[1]).toEqual({ path: "/Users/me/Downloads", mode: "copy", onlyFinancial: true });
    expect(screen.queryByTestId("suggest-downloads")).toBeNull();
  });

  it("switches copy and move, statements only, pause, and removes", async () => {
    const f = fake([dl]);
    render(Folders, { invoke: f.invoke });
    await screen.findByTestId("watched-row");
    expect(screen.getByText(/Last looked 2026-12-16 09:15, filed 2/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Move" }));
    await waitFor(() => expect(f.list()[0].mode).toBe("move"));
    expect(screen.getByRole("button", { name: "Move" }).getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(screen.getByLabelText("Only statements and bills from Downloads"));
    await waitFor(() => expect(f.list()[0].onlyFinancial).toBe(false));
    await fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(await screen.findByTestId("paused-badge")).toBeTruthy();
    expect(f.list()[0].paused).toBe(true);
    await fireEvent.click(screen.getByRole("button", { name: "Stop watching Downloads" }));
    expect(await screen.findByTestId("no-watched")).toBeTruthy();
  });

  it("adds a picked or typed folder and checks now", async () => {
    const f = fake([dl]);
    render(Folders, { invoke: f.invoke });
    await screen.findByTestId("watched-row");
    await fireEvent.click(screen.getByTestId("add-watched"));
    await waitFor(() => expect(screen.getAllByTestId("watched-row")).toHaveLength(2));
    await fireEvent.input(screen.getByLabelText("Folder to watch"), { target: { value: " /Volumes/Scans " } });
    await fireEvent.click(screen.getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getAllByTestId("watched-row")).toHaveLength(3));
    await fireEvent.click(screen.getByTestId("check-watched"));
    expect((await screen.findByTestId("folders-note")).textContent).toMatch(/Filed 1 document\./);
  });

  it("shows why a folder can't be watched", async () => {
    render(Folders, {
      invoke: async (c: string) => {
        if (c === "add_watched_folder") throw new Error("Golden already watches that folder.");
        return c === "watched_folders" ? [] : null;
      },
    });
    await fireEvent.input(screen.getByLabelText("Folder to watch"), { target: { value: "/x" } });
    await fireEvent.click(screen.getByRole("button", { name: "Watch" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/already watches/);
  });
});
