import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import SuggestionBanner from "./SuggestionBanner.svelte";

afterEach(cleanup);

describe("Suggestion banner", () => {
  it("stays hidden with nothing waiting", async () => {
    render(SuggestionBanner, { invoke: async () => 0, onreview: () => {} });
    await Promise.resolve();
    expect(screen.queryByTestId("suggestion-banner")).toBeNull();
  });

  it("counts waiting suggestions and opens the review", async () => {
    let opened = false;
    render(SuggestionBanner, { invoke: async () => 2, onreview: () => (opened = true) });
    const b = await screen.findByTestId("suggestion-banner");
    expect(b.textContent).toContain("2 changes");
    await fireEvent.click(screen.getByTestId("suggestion-review"));
    expect(opened).toBe(true);
  });

  it("says a change for one, and ignores errors", async () => {
    render(SuggestionBanner, { invoke: async () => 1, onreview: () => {} });
    expect((await screen.findByTestId("suggestion-banner")).textContent).toContain("a change");
    cleanup();
    render(SuggestionBanner, { invoke: async () => { throw new Error("no"); }, onreview: () => {} });
    await Promise.resolve();
    expect(screen.queryByTestId("suggestion-banner")).toBeNull();
  });
});
