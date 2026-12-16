import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render } from "@testing-library/svelte";

afterEach(cleanup);
import Logo from "./Logo.svelte";
import { BRANDS, FALLBACK, colorFor, findBrand, initials, markFor } from "./logos";

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

describe("brand directory", () => {
  it("has unique keys, colours and a domain for every company", () => {
    expect(new Set(BRANDS.map((b) => b.key)).size).toBe(BRANDS.length);
    for (const b of BRANDS) {
      expect(b.color).toMatch(/^#[0-9a-f]{6}$/);
      expect(b.domain).toMatch(/^[a-z0-9.-]+\.[a-z]+$/);
      expect(b.match.length).toBeGreaterThan(0);
      expect(contrast(b.color, b.fg), b.name).toBeGreaterThanOrEqual(3);
    }
  });

  it("finds companies in account names and messy payee text", () => {
    expect(findBrand("Chase Sapphire Reserve")?.name).toBe("Chase");
    expect(findBrand("NETFLIX.COM 866-579-7172 CA")?.name).toBe("Netflix");
    expect(findBrand("AMZN Mktp US*2K3LL0")?.name).toBe("Amazon");
    expect(findBrand("APPLE.COM/BILL")?.name).toBe("Apple");
    expect(findBrand("Apple Card")?.name).toBe("Apple Card");
    expect(findBrand("Google Fiber monthly")?.name).toBe("Google Fiber");
    expect(findBrand("PG&E web payment")?.name).toBe("Pacific Gas and Electric");
    expect(findBrand("AT&T Wireless")?.name).toBe("AT&T");
  });

  it("matches whole words only", () => {
    expect(findBrand("Online purchase")).toBeNull();
    expect(findBrand("Attic storage")).toBeNull();
    expect(findBrand("")).toBeNull();
    expect(findBrand(undefined)).toBeNull();
  });
});

describe("monogram", () => {
  it("uses one or two letters and skips filler", () => {
    expect(initials("Bank of America")).toBe("BA");
    expect(initials("netflix.com")).toBe("N");
    expect(initials("SQ *Blue Bottle Coffee")).toBe("BB");
    expect(initials("The Home Depot")).toBe("HD");
    expect(initials("401k")).toBe("4");
    expect(initials("Joe's Garage")).toBe("JG");
    expect(initials("  ")).toBe("?");
  });

  it("gives an unknown name the same colour every time, with readable white text", () => {
    expect(colorFor("Joe's Garage")).toBe(colorFor("JOE'S GARAGE"));
    for (const c of FALLBACK) expect(contrast(c, "#ffffff"), c).toBeGreaterThanOrEqual(4.5);
  });

  it("uses brand colours for a known company", () => {
    const m = markFor("Chase Freedom");
    expect(m.bg).toBe("#117aca");
    expect(m.text).toBe("C");
    expect(markFor("Ally Bank Savings").text).toBe("A");
    expect(markFor("AT&T Wireless").text).toBe("AT");
    expect(markFor("Joe's Garage").brand).toBeNull();
  });
});

describe("Logo", () => {
  it("draws the initial circle when there is no image", () => {
    const { getByTestId } = render(Logo, { name: "Netflix" });
    const el = getByTestId("logo");
    expect(el.textContent?.trim()).toBe("N");
    expect(el.getAttribute("aria-hidden")).toBe("true");
    expect(el.dataset.brand).toBe("netflix");
    expect(el.querySelector("img")).toBeNull();
  });

  it("shows an allowed image and falls back to the circle if it fails", async () => {
    const { getByTestId } = render(Logo, { name: "Chase", src: "data:image/png;base64,AAAA" });
    const img = getByTestId("logo").querySelector("img")!;
    expect(img).not.toBeNull();
    img.dispatchEvent(new Event("error"));
    await Promise.resolve();
    await new Promise((r) => setTimeout(r));
    expect(getByTestId("logo").querySelector("img")).toBeNull();
    expect(getByTestId("logo").textContent?.trim()).toBe("C");
  });
});
