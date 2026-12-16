import { describe, expect, it } from "vitest";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

// Every CSS variable a screen uses must be one the theme defines. An unknown
// name silently falls back to its default (often a light colour such as #fff),
// which is how the command palette turned white in dark mode.
const src = join(__dirname, "..");

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) return name === "node_modules" ? [] : files(p);
    return /\.(svelte|css)$/.test(name) ? [p] : [];
  });
}

// Set from code at run time or by a warning tint with a sensible fallback.
const ALLOWED = new Set(["--p", "--warn"]);

describe("theme tokens", () => {
  const all = files(src).map((p) => ({ p, text: readFileSync(p, "utf8") }));
  const defined = new Set(all.flatMap(({ text }) => [...text.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1])));

  it("uses only CSS variables the theme defines", () => {
    const unknown = all.flatMap(({ p, text }) =>
      [...text.matchAll(/var\((--[\w-]+)/g)]
        .map((m) => m[1])
        .filter((v) => !defined.has(v) && !ALLOWED.has(v))
        .map((v) => `${p.slice(src.length + 1)}: ${v}`),
    );
    expect(unknown).toEqual([]);
  });

  it("gives the command palette the theme's surface and text colours", () => {
    const css = readFileSync(join(src, "lib/CommandPalette.svelte"), "utf8");
    expect(css).toMatch(/\.palette \{[^}]*background: var\(--surface\)/);
    expect(css).not.toMatch(/#fff\b/i);
  });
});
