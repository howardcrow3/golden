import { describe, expect, it } from "vitest";

// Every CSS variable a screen uses must be one the theme defines. An unknown
// name silently falls back to its default (often a light colour such as #fff),
// which is how the command palette turned white in dark mode.
// Vitest blanks .css imports, so CSS files are read from disk by the paths the glob finds.
const globbed = import.meta.glob("../**/*.{svelte,css}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as { readFileSync(p: URL, enc: "utf8"): string };
const sources: Record<string, string> = Object.fromEntries(
  Object.entries(globbed).map(([p, text]) => [p, p.endsWith(".css") ? fs.readFileSync(new URL(p, import.meta.url), "utf8") : text]),
);

// Set from code at run time or by a warning tint with a sensible fallback.
const ALLOWED = new Set(["--p", "--warn"]);

describe("theme tokens", () => {
  const all = Object.entries(sources).map(([p, text]) => ({ p, text }));
  const defined = new Set(all.flatMap(({ text }) => [...text.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1])));

  it("uses only CSS variables the theme defines", () => {
    const unknown = all.flatMap(({ p, text }) =>
      [...text.matchAll(/var\((--[\w-]+)/g)]
        .map((m) => m[1])
        .filter((v) => !defined.has(v) && !ALLOWED.has(v))
        .map((v) => `${p}: ${v}`),
    );
    expect(unknown).toEqual([]);
  });

  it("gives the command palette the theme's surface and text colours", () => {
    const css = sources["./CommandPalette.svelte"];
    expect(css).toMatch(/\.palette \{[^}]*background: var\(--surface\)/);
    expect(css).not.toMatch(/#fff\b/i);
  });
});
