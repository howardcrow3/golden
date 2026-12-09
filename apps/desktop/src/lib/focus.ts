// "What do you most want to know?": asked at the end of guided setup, then used to lead the
// Overview with that question and to put the matching question first in Ask.

export type FocusKey = "retire" | "enough" | "spending" | "safe" | "tax";

export const FOCI: { key: FocusKey; label: string; page: string; ask: string }[] = [
  { key: "retire", label: "When can I retire?", page: "Retirement", ask: "Is my plan complete?" },
  { key: "enough", label: "Am I saving enough?", page: "Retirement", ask: "How much did I save last quarter?" },
  { key: "spending", label: "Where does my money go?", page: "Transactions", ask: "How much did I spend last month?" },
  { key: "safe", label: "How much can I spend safely?", page: "Retirement", ask: "What is my net worth?" },
  { key: "tax", label: "How can I pay less tax?", page: "Tax estimate", ask: "What did I earn this year?" },
];

const KEY = "golden.focus";

export function loadFocus(): FocusKey | "" {
  try {
    const v = localStorage.getItem(KEY) ?? "";
    return FOCI.some((f) => f.key === v) ? (v as FocusKey) : "";
  } catch {
    return "";
  }
}

export function saveFocus(k: FocusKey | ""): void {
  try {
    if (k) localStorage.setItem(KEY, k);
    else localStorage.removeItem(KEY);
  } catch {
    /* ignore */
  }
}

/** Example questions with the one for `focus` first. */
export function orderExamples(examples: string[], focus: FocusKey | ""): string[] {
  const first = FOCI.find((f) => f.key === focus)?.ask;
  if (!first) return examples;
  return [first, ...examples.filter((e) => e !== first)];
}
