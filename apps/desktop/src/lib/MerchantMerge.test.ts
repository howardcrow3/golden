import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import MerchantMerge from "./MerchantMerge.svelte";

afterEach(cleanup);

const group = { key: "amazon|a|b", suggested: "AMAZON.COM", names: [{ name: "AMAZON.COM", lines: 4 }, { name: "AMZN Mktp", lines: 2 }] };

describe("MerchantMerge", () => {
  it("merges the ticked names under the name to keep", async () => {
    let groups = [group];
    const calls: [string, unknown][] = [];
    const invoke = async (c: string, a?: unknown) => {
      calls.push([c, a]);
      if (c === "merchant_lookalikes") return groups;
      if (c === "merge_merchants") return (groups = [], 6);
    };
    render(MerchantMerge, { props: { invoke } });
    const name = await screen.findByLabelText("Name to keep for AMAZON.COM");
    await fireEvent.input(name, { target: { value: "Amazon" } });
    await fireEvent.click(screen.getByRole("button", { name: "Merge" }));
    expect(calls).toContainEqual(["merge_merchants", { names: ["AMAZON.COM", "AMZN Mktp"], into: "Amazon" }]);
    expect((await screen.findByRole("status")).textContent).toContain("6 lines now show as Amazon");
  });

  it("stops suggesting a group that isn't the same shop", async () => {
    let groups = [group];
    const calls: string[] = [];
    const invoke = async (c: string) => {
      calls.push(c);
      if (c === "merchant_lookalikes") return groups;
      if (c === "dismiss_lookalike") groups = [];
    };
    render(MerchantMerge, { props: { invoke } });
    await fireEvent.click(await screen.findByRole("button", { name: "Not the same" }));
    expect(calls).toContain("dismiss_lookalike");
    expect(await screen.findByText("No look-alike names right now.")).toBeTruthy();
  });
});
