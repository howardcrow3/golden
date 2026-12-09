/** A guided tour that answers questions about the user's own numbers, one stop at a time. */
export interface TourStop {
  /** What this stop shows, in a few words. */
  title: string;
  /** The question asked of the user's own data. */
  question: string;
  /** The page that holds the detail. */
  page: string;
  /** One line on what the page lets you do. */
  tip: string;
}

export const TOUR: TourStop[] = [
  { title: "Where your money goes", question: "How much did I spend last month?", page: "Transactions", tip: "Every transaction, with categories you can fix and rules that remember the fix." },
  { title: "What comes in", question: "What did I earn this year?", page: "Transactions", tip: "Income is matched with transfers so nothing is counted twice." },
  { title: "What you own", question: "What is my net worth?", page: "Overview", tip: "Balances from your statements or linked banks, added up." },
  { title: "Your plan", question: "Is my plan complete?", page: "Retirement", tip: "Your chance of success, how long money lasts, and what is still assumed." },
  { title: "What you save", question: "How much did I save last quarter?", page: "What if", tip: "Then try a change on What if: retire later, spend less, or move." },
];

/** The stop after `i`, or null at the end. */
export function nextStop(i: number): number | null {
  return i + 1 < TOUR.length ? i + 1 : null;
}
