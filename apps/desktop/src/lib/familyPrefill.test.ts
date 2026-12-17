import { describe, expect, it } from "vitest";
import { addPeople, queueFamilyPerson, sameName, takeFamilyPeople } from "./familyPrefill";
import { newChild, newPerson, type Form } from "./household";

function form(names: string[], kids: string[] = []): Form {
  return {
    people: names.map((n) => ({ ...newPerson(), name: n })),
    children: kids.map((n) => ({ ...newChild(2026), name: n })),
  } as unknown as Form;
}

describe("family prefill", () => {
  it("queues each person once and empties on take", () => {
    queueFamilyPerson({ name: "Jordan Sample", role: "joint owner", accounts: ["Fidelity Joint 0645"] });
    queueFamilyPerson({ name: "JORDAN SAMPLE", role: "owner", accounts: ["Fidelity Roth IRA 8397"] });
    expect(takeFamilyPeople().map((p) => p.name)).toEqual(["Jordan Sample"]);
    expect(takeFamilyPeople()).toEqual([]);
  });

  it("matches names ignoring case and punctuation", () => {
    expect(sameName("Sam Q. Sample III", "SAM Q SAMPLE III")).toBe(true);
    expect(sameName("", "")).toBe(false);
  });

  it("adds owners as adults, filling an unnamed first row", () => {
    const f = form([""]);
    const added = addPeople(
      f,
      [
        { name: "Alex Sample", role: "joint owner", accounts: [] },
        { name: "Jordan Sample", role: "joint owner", accounts: [] },
      ],
      2026,
    );
    expect(added).toEqual(["Alex Sample", "Jordan Sample"]);
    expect(f.people.map((p) => p.name)).toEqual(["Alex Sample", "Jordan Sample"]);
    expect(f.people[1].relationship).toBe("spouse");
  });

  it("adds a custodial child and a beneficiary as dependents, birth year left to fill", () => {
    const f = form(["Alex Sample"]);
    addPeople(
      f,
      [
        { name: "Sam Sample", role: "child", accounts: [] },
        { name: "Pat Sample", role: "beneficiary", accounts: [] },
      ],
      2026,
    );
    expect(f.children.map((c) => [c.name, c.relationship, c.birthYear])).toEqual([
      ["Sam Sample", "", ""],
      ["Pat Sample", "dependent", ""],
    ]);
  });

  it("leaves people already in Family alone", () => {
    const f = form(["Alex Sample"], ["Sam Sample"]);
    expect(addPeople(f, [{ name: "alex sample", role: "owner", accounts: [] }, { name: "Sam Sample", role: "child", accounts: [] }], 2026)).toEqual([]);
    expect(f.people.length).toBe(1);
    expect(f.children.length).toBe(1);
  });
});
