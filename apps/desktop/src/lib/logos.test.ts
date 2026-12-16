import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render } from "@testing-library/svelte";

afterEach(() => {
  cleanup();
  resetLogos();
});
import Logo from "./Logo.svelte";
import { BRANDS, FALLBACK, colorFor, findBrand, initials, markFor, textOn } from "./logos";
import { companyImage, imageFor, resetLogos, setBankLogos, setCompanyLogos } from "./logoImages.svelte";

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

describe("brand directory", () => {
  it("bundles only plain path marks", () => {
    const withIcons = BRANDS.filter((b) => b.icon);
    expect(withIcons.length).toBeGreaterThan(30);
    for (const b of withIcons) expect(b.icon, b.name).toMatch(/^[MmLlHhVvCcSsQqTtAaZz0-9.,\s-]+$/);
  });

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
  it("draws a bundled brand mark, or the initial when there is none", () => {
    const nf = render(Logo, { name: "Netflix" }).getByTestId("logo");
    expect(nf.querySelector("svg path")?.getAttribute("d")).toBe(findBrand("Netflix")?.icon);
    cleanup();
    const { getByTestId } = render(Logo, { name: "Puget Sound Energy" });
    const el = getByTestId("logo");
    expect(el.querySelector("svg")).toBeNull();
    expect(el.textContent?.trim()).toBe("P");
    expect(el.getAttribute("aria-hidden")).toBe("true");
    expect(el.dataset.brand).toBe("puget-sound-energy");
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
    expect(getByTestId("logo").querySelector("svg")).not.toBeNull();
  });
});

describe("bank logos from a connection", () => {
  const bank = (institution: string, logo = "", color = "") => ({ itemId: institution, institution, cursor: "", status: "active", logo, color });

  it("gives accounts named after a linked bank its logo", () => {
    setBankLogos([bank("Chase", "data:image/png;base64,AAAA"), bank("Chase Business", "data:image/png;base64,BBBB")]);
    expect(imageFor("Chase Total Checking ••4821")).toBe("data:image/png;base64,AAAA");
    expect(imageFor("Chase Business Checking")).toBe("data:image/png;base64,BBBB");
    expect(imageFor("Purchase at Chasers")).toBeNull();
    expect(imageFor(undefined)).toBeNull();
  });

  it("draws the bank's logo without being handed one", () => {
    setBankLogos([bank("Chase", "data:image/png;base64,AAAA")]);
    const { getByTestId } = render(Logo, { name: "Chase Total Checking" });
    expect(getByTestId("logo").querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA");
  });

  it("uses an unknown bank's own colour with readable text", () => {
    setBankLogos([bank("Tiny Valley CU", "", "#ffe600")]);
    const el = render(Logo, { name: "Tiny Valley CU Savings" }).getByTestId("logo");
    expect(el.style.background).toBe("rgb(255, 230, 0)");
    expect(el.style.color).toBe("rgb(17, 17, 17)");
    expect(textOn("#000000")).toBe("#ffffff");
  });
});

describe("company logos", () => {
  it("are used only while turned on", () => {
    setCompanyLogos(true, [{ key: "netflix", image: "data:image/png;base64,NNNN" }]);
    expect(companyImage("netflix")).toBe("data:image/png;base64,NNNN");
    const { getByTestId } = render(Logo, { name: "NETFLIX.COM" });
    expect(getByTestId("logo").querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,NNNN");
    setCompanyLogos(false);
    expect(companyImage("netflix")).toBeNull();
  });
});
