import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import App from "../App.svelte";
import { amountsHidden, formatCents, maskAmountText, setHideAmounts } from "./money";
import { maskAmounts } from "./maskAmounts";

afterEach(() => {
  cleanup();
  setHideAmounts(false);
  try {
    localStorage.clear();
  } catch {
    // ignore
  }
});

describe("hide amounts", () => {
  it("masks formatted dollars and restores them", () => {
    expect(formatCents(123456)).toBe("$1,234.56");
    setHideAmounts(true);
    expect(amountsHidden()).toBe(true);
    expect(formatCents(123456)).toBe("$•••••");
    expect(formatCents(-5, { whole: true })).toBe("$•••••");
    setHideAmounts(false);
    expect(formatCents(123456)).toBe("$1,234.56");
  });

  it("shows the real app icon next to the name in the sidebar, not a letter tile", () => {
    render(App);
    const icon = screen.getByTestId("app-icon");
    expect(icon.querySelector("rect")?.getAttribute("fill")).toBe("#D4A853");
    expect(icon.parentElement?.textContent).toBe("Golden");
  });

  it("is an on/off switch in the sidebar that is remembered and says when amounts are hidden", async () => {
    render(App);
    const sw = screen.getByRole("switch", { name: "Hide amounts" });
    expect(sw.getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText(/Amounts are hidden/)).toBeNull();
    await fireEvent.click(sw);
    expect(amountsHidden()).toBe(true);
    expect(screen.getByRole("switch", { name: "Hide amounts" }).getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText(/Amounts are hidden/)).toBeTruthy();
    expect(localStorage.getItem("golden.hideAmounts")).toBe("1");
    await fireEvent.click(screen.getByRole("button", { name: "Show amounts" }));
    expect(amountsHidden()).toBe(false);
    expect(screen.getByRole("switch", { name: "Hide amounts" }).getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText(/Amounts are hidden/)).toBeNull();
    expect(localStorage.getItem("golden.hideAmounts")).toBe("0");
  });

  it("masks dollar figures in text the app did not format itself", () => {
    expect(maskAmountText("You could save $1,200 a year, or -$45.50 a month.")).toBe("You could save $••••• a year, or $••••• a month.");
    expect(maskAmountText("Axis $1.2M and $85K, 12% and 2026")).toBe("Axis $••••• and $•••••, 12% and 2026");
    expect(maskAmountText("No money here: 401(k), age 67")).toBe("No money here: 401(k), age 67");
  });

  it("masks figures already on screen and ones that arrive later, and stops when off", async () => {
    const box = document.createElement("div");
    box.innerHTML = "<p>Balance $12,345</p><svg><text>$1.5M</text></svg>";
    document.body.append(box);
    const a = maskAmounts(box, true);
    expect(box.textContent).toBe("Balance $•••••$•••••");
    const late = document.createElement("span");
    late.textContent = "Spent $99.10";
    box.append(late);
    (box.querySelector("p")!.firstChild as Text).data = "Balance $7";
    await new Promise((r) => setTimeout(r, 0));
    expect(late.textContent).toBe("Spent $•••••");
    expect(box.querySelector("p")!.textContent).toBe("Balance $•••••");
    a.update(false);
    late.textContent = "Spent $5";
    await new Promise((r) => setTimeout(r, 0));
    expect(late.textContent).toBe("Spent $5");
    a.destroy();
    box.remove();
  });
});
