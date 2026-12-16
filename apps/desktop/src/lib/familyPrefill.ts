import { newChild, newPerson, type Form } from "./household";
import type { PersonSuggestion } from "./api";

/** Someone a statement named, waiting to be added on Settings > Family. */
let pending: PersonSuggestion[] = [];

/** Ask Settings > Family to add this person the next time it opens. */
export function queueFamilyPerson(p: PersonSuggestion): void {
  if (!pending.some((q) => sameName(q.name, p.name))) pending.push(p);
}

/** Take the people waiting to be added, clearing the queue. */
export function takeFamilyPeople(): PersonSuggestion[] {
  const out = pending;
  pending = [];
  return out;
}

export function sameName(a: string, b: string): boolean {
  const norm = (s: string) => s.toLowerCase().replace(/[^a-z ]/g, "").split(/\s+/).filter(Boolean).join(" ");
  return norm(a) !== "" && norm(a) === norm(b);
}

/**
 * Add the people to the form: owners and joint owners as adults (the first
 * fills an unnamed "You" row), children and beneficiaries as dependents.
 * Someone already in the form is left alone. Returns the names added.
 */
export function addPeople(f: Form, people: PersonSuggestion[], thisYear: number): string[] {
  const added: string[] = [];
  for (const p of people) {
    const known = f.people.some((q) => sameName(q.name, p.name)) || f.children.some((c) => sameName(c.name, p.name));
    if (known) continue;
    const adult = p.role === "owner" || p.role === "joint owner";
    if (adult && f.people.length && !f.people[0].name.trim()) {
      f.people[0].name = p.name;
    } else if (adult && f.people.length < 4) {
      f.people.push({ ...newPerson(), name: p.name, relationship: "spouse" });
    } else {
      // A child on a custodial account, or a named beneficiary. The birth date
      // is not on a statement, so the year is left for the person to fill in.
      f.children.push({ ...newChild(thisYear), name: p.name, birthYear: "", relationship: p.role === "child" ? "" : "dependent" });
    }
    added.push(p.name);
  }
  return added;
}
