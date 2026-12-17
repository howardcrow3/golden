import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import AccountMenu from "./AccountMenu.svelte";
import { accountHeader, menuRows } from "./accountMenu";
import type { LicenseStatus } from "./api";

afterEach(() => {
  cleanup();
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
});

const lic = (state: LicenseStatus["state"], daysLeft: number | null = null): LicenseStatus => ({ state, daysLeft, canEdit: state !== "expired", plaidActive: false });

describe("accountHeader", () => {
  it("shows a Licensed tag and no Buy once bought", () => {
    expect(accountHeader(lic("licensed"))).toMatchObject({ name: "Golden", tag: { text: "Licensed", tone: "ok" }, buy: false });
  });
  it("offers Buy only near the end of the trial or after it", () => {
    expect(accountHeader(lic("trial", 10)).buy).toBe(false);
    expect(accountHeader(lic("trial", 2)).buy).toBe(true);
    expect(accountHeader(lic("expired")).buy).toBe(true);
  });
  it("has no tag until the licence is known", () => {
    expect(accountHeader(null)).toMatchObject({ tag: null, buy: false });
  });
});

describe("menuRows", () => {
  it("leaves Feedback out of the settings rows", () => {
    expect(menuRows(["Licence", "AI", "Feedback"] as const)).toEqual(["Licence", "AI"]);
  });
});

describe("AccountMenu", () => {
  it("opens one calm column: header, settings rows, feedback and icon theme buttons", async () => {
    render(AccountMenu, { lic: lic("licensed"), canFeedback: true, onsettings: () => {} });
    await fireEvent.click(screen.getByTestId("account"));
    const menu = screen.getByTestId("account-menu");
    expect(menu.textContent).toContain("Golden");
    expect(screen.getByTestId("menu-licence").textContent).toBe("Licensed");
    expect(screen.queryByText("Thanks for buying Golden.")).toBeNull();
    const rows = screen.getAllByRole("menuitem").map((b) => b.textContent);
    expect(rows).toEqual(["Family", "Licence", "AI", "Usage", "Assistants", "Business", "Folders", "Privacy", "Backups", "Terms", "About", "Send feedback"]);
    for (const name of ["Match system", "Light", "Dark"]) expect(screen.getByRole("button", { name })).toBeTruthy();
  });
  it("hides Send feedback when feedback is not available", async () => {
    render(AccountMenu, { lic: lic("licensed"), onsettings: () => {} });
    await fireEvent.click(screen.getByTestId("account"));
    expect(screen.queryByText("Send feedback")).toBeNull();
  });
  it("opens the right settings tab and closes", async () => {
    const onsettings = vi.fn();
    render(AccountMenu, { lic: lic("expired"), canFeedback: true, onsettings });
    await fireEvent.click(screen.getByTestId("account"));
    await fireEvent.click(screen.getByTestId("menu-buy"));
    expect(onsettings).toHaveBeenLastCalledWith("Licence");
    expect(screen.queryByTestId("account-menu")).toBeNull();
    await fireEvent.click(screen.getByTestId("account"));
    await fireEvent.click(screen.getByText("Send feedback"));
    expect(onsettings).toHaveBeenLastCalledWith("Feedback");
  });
  it("switches and remembers the theme", async () => {
    render(AccountMenu, { lic: lic("licensed"), onsettings: () => {} });
    await fireEvent.click(screen.getByTestId("account"));
    await fireEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(localStorage.getItem("golden.theme")).toBe("dark");
    expect(screen.getByRole("button", { name: "Dark" }).getAttribute("aria-pressed")).toBe("true");
    await fireEvent.click(screen.getByRole("button", { name: "Match system" }));
    expect(document.documentElement.hasAttribute("data-theme")).toBe(false);
  });
  it("shows the licence status in the pill", () => {
    render(AccountMenu, { lic: lic("trial", 1), onsettings: () => {} });
    expect(screen.getByTestId("badge").textContent).toBe("Trial · 1 day left");
  });
});
