import { describe, expect, it } from "vitest";
import { buildChecklist, dueReason, suggestedWill, summarize, willText, withEntry, blankDoc } from "./estateDocs";

const today = new Date(2026, 11, 16);
const base = { people: [{ name: "Alex", birthDate: "1980-01-01", retireAge: 65, ssAnnualCents: 0 }, { name: "Sam", birthDate: "1982-01-01", retireAge: 65, ssAnnualCents: 0 }], children: [], home: null, cashCents: 1_000_000, taxableCents: 0, traditionalCents: 5_000_000, rothCents: 0 };

describe("estate documents checklist", () => {
  it("gives each adult their own papers and suggests household ones from the facts", () => {
    const rows = buildChecklist(base, { docs: [], wills: [] }, today);
    expect(rows.filter((r) => r.kind === "will").map((r) => r.person)).toEqual(["Alex", "Sam"]);
    expect(rows.find((r) => r.kind === "guardian")?.suggested).toBe(false);
    expect(rows.find((r) => r.kind === "trust")?.suggested).toBe(false);
    expect(rows.find((r) => r.kind === "lifeInsurance")?.suggested).toBe(true);

    const withKidAndHome = buildChecklist({ ...base, children: [{ name: "Kim", birthYear: 2015, childcareCents: 0, collegeCents: 0 }], home: { valueCents: 50_000_000, basisCents: 0, mortgageBalanceCents: 20_000_000 } as never }, { docs: [], wills: [] }, today);
    expect(withKidAndHome.find((r) => r.kind === "guardian")?.suggested).toBe(true);
    expect(withKidAndHome.find((r) => r.kind === "trust")?.why).toContain("home");
  });

  it("works with no people entered and counts what is done", () => {
    const rows = buildChecklist({ ...base, people: [] }, { docs: [{ ...blankDoc("will", "You"), status: "have", reviewed: "2025-01" }, { ...blankDoc("poa", "You"), status: "missing" }, { ...blankDoc("trust", ""), status: "na" }] , wills: [] }, today);
    const s = summarize(rows);
    expect(rows.find((r) => r.kind === "will")?.person).toBe("You");
    expect(s.done).toBe(1);
    expect(s.toDo).toBe(1);
    expect(s.unanswered).toBe(s.suggested - 2);
  });

  it("flags old documents and ones signed before a child was born", () => {
    const old = { ...blankDoc("poa", "Alex"), status: "have" as const, reviewed: "2019-06" };
    expect(dueReason(old, "poa", 0, today)).toContain("7 years");
    const will = { ...blankDoc("will", "Alex"), status: "have" as const, reviewed: "2023-06" };
    expect(dueReason(will, "will", 2024, today)).toContain("2024");
    expect(dueReason({ ...will, status: "missing" }, "will", 2024, today)).toBe("");
  });

  it("drops blank entries and replaces an entry for the same document", () => {
    let saved = withEntry({ docs: [], wills: [] }, { ...blankDoc("will", "Alex"), status: "have" });
    saved = withEntry(saved, { ...blankDoc("will", "Alex"), status: "update" });
    expect(saved.docs).toHaveLength(1);
    expect(saved.docs[0].status).toBe("update");
    expect(withEntry(saved, blankDoc("will", "Alex")).docs).toHaveLength(0);
  });

  it("suggests a will from the household and writes it out", () => {
    const w = suggestedWill("Alex", ["Sam"], ["Kim", "Lee"], true);
    expect(w.executor).toBe("Sam");
    expect(w.guardian).toBe("Sam");
    expect(w.rest).toContain("Kim, Lee in equal shares");
    const text = willText({ ...w, gifts: "Ring to Kim" });
    expect(text).toContain("Will worksheet for Alex");
    expect(text).toContain("Backup executor: (not decided yet)");
    expect(text).toContain("Ring to Kim");
    expect(text).toContain("It is not a will.");
  });
});
