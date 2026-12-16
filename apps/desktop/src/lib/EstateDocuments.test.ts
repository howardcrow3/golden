import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import EstateDocuments from "./EstateDocuments.svelte";

const household = { people: [{ name: "Alex", birthDate: "1980-01-01", retireAge: 65, ssAnnualCents: 0 }], children: [{ name: "Kim", birthYear: 2016, childcareCents: 0, collegeCents: 0 }], home: null, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, streams: [], filing: "single", state: "WA", spendingCents: 0, picks: {} };

function fake(isSaved: boolean) {
  let stored = { docs: [] as unknown[], wills: [] as unknown[] };
  const saves: unknown[] = [];
  const invoke = async (cmd: string, raw?: Record<string, unknown>) => {
    if (cmd === "household") return household;
    if (cmd === "household_is_saved") return isSaved;
    if (cmd === "estate_documents") return stored;
    if (cmd === "save_estate_documents") { stored = raw!.docs as typeof stored; saves.push(stored); return stored; }
    return null;
  };
  return { invoke, saves };
}

describe("EstateDocuments", () => {
  afterEach(cleanup);

  it("lists the documents for the household and saves an answer", async () => {
    const { invoke, saves } = fake(false);
    render(EstateDocuments, { invoke, today: new Date(2026, 11, 16) });
    await waitFor(() => screen.getByTestId("ed-row-will-Alex"));
    expect(screen.getByTestId("ed-example")).toBeTruthy();
    expect(screen.getByTestId("ed-row-guardian-household").textContent).not.toContain("Maybe not needed");
    expect(screen.getByTestId("ed-done").textContent).toBe(`0 of ${screen.getByTestId("ed-unanswered").textContent}`);
    await fireEvent.change(screen.getByLabelText("Will for Alex"), { target: { value: "have" } });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect((saves[0] as { docs: { kind: string; status: string }[] }).docs[0]).toMatchObject({ kind: "will", status: "have" });
    await waitFor(() => expect(screen.getByTestId("ed-done").textContent?.startsWith("1 of")).toBe(true));
  });

  it("fills the will worksheet with suggestions and saves changes as the person's own", async () => {
    const { invoke, saves } = fake(true);
    render(EstateDocuments, { invoke, today: new Date(2026, 11, 16) });
    await waitFor(() => screen.getByTestId("ed-row-will-Alex"));
    await fireEvent.click(screen.getByText("Will worksheet"));
    expect(screen.queryByTestId("ed-example")).toBeNull();
    expect(screen.getByTestId("ed-will-suggested")).toBeTruthy();
    expect((screen.getByLabelText(/Everything else goes to/) as HTMLInputElement).value).toBe("Kim");
    expect(screen.getByLabelText(/Guardian for children under 18/)).toBeTruthy();
    await fireEvent.change(screen.getByLabelText(/^Executor/), { target: { value: "Jo" } });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect((saves[0] as { wills: { person: string; executor: string; rest: string }[] }).wills[0]).toMatchObject({ person: "Alex", executor: "Jo", rest: "Kim" });
    await waitFor(() => expect(screen.queryByTestId("ed-will-suggested")).toBeNull());
  });
});
