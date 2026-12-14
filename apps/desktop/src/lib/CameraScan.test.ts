import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import CameraScan from "./CameraScan.svelte";

afterEach(cleanup);
// jsdom has no media playback.
HTMLMediaElement.prototype.play = vi.fn(async () => undefined);

function setup(media?: unknown) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "file_scan") return [{ original: "Scan.pdf", name: "2026-11-14 Puget Sound Energy bill.pdf", kind: "Bill", filedAs: "Bills/x.pdf", documentId: 1, imported: null, duplicate: false, note: null }];
    return undefined;
  });
  const stopTrack = vi.fn();
  const camera = media ?? {
    getUserMedia: vi.fn(async () => ({ getTracks: () => [{ stop: stopTrack }] })),
    enumerateDevices: vi.fn(async () => [
      { kind: "videoinput", deviceId: "a", label: "FaceTime HD Camera" },
      { kind: "videoinput", deviceId: "b", label: "Howard's iPhone Camera" },
    ]),
  };
  let n = 0;
  const grab = vi.fn(async () => new Uint8Array([0xff, 0xd8, 0xff, ++n]));
  const onfiled = vi.fn();
  render(CameraScan, { invoke, media: camera as never, grab, onfiled });
  return { calls, grab, onfiled, stopTrack };
}

describe("CameraScan", () => {
  it("takes pages, lets one be removed, and files the rest as one scan", async () => {
    const { calls, onfiled, stopTrack } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Scan with camera" }));
    await screen.findByLabelText("Camera");
    await fireEvent.click(screen.getByRole("button", { name: "Take page 1" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Take page 2" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Take page 3" }));
    await waitFor(() => expect(screen.getAllByTestId("scan-page").length).toBe(3));
    await fireEvent.click(screen.getByRole("button", { name: "Remove page 2" }));
    await fireEvent.click(screen.getByRole("button", { name: "Done, file 2 pages" }));
    await waitFor(() => expect(onfiled).toHaveBeenCalled());
    const args = calls.find(([c]) => c === "file_scan")?.[1] as { pages: number[][]; stamp: string };
    expect(args.pages).toEqual([[0xff, 0xd8, 0xff, 1], [0xff, 0xd8, 0xff, 3]]);
    expect(args.stamp).toMatch(/^\d{4}-\d{2}-\d{2} \d{4}$/);
    expect(stopTrack).toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says when the camera isn't allowed", async () => {
    const denied = Object.assign(new Error("denied"), { name: "NotAllowedError" });
    setup({ getUserMedia: vi.fn(async () => { throw denied; }), enumerateDevices: vi.fn(async () => []) });
    await fireEvent.click(screen.getByRole("button", { name: "Scan with camera" }));
    expect((await screen.findByRole("alert")).textContent).toContain("isn't allowed to use the camera");
    expect((screen.getByRole("button", { name: "Take page 1" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("says when there is no camera at all", async () => {
    setup({});
    await fireEvent.click(screen.getByRole("button", { name: "Scan with camera" }));
    expect((await screen.findByRole("alert")).textContent).toContain("No camera is available");
  });

  it("can be cancelled without filing anything", async () => {
    const { calls } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Scan with camera" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Take page 1" }));
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls.some(([c]) => c === "file_scan")).toBe(false);
  });
});
