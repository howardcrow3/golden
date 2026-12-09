// Three quick questions that suggest a risk profile, instead of picking one cold.
import type { RiskProfile } from "./api";

export const QUESTIONS: { key: string; text: string; answers: { label: string; points: number }[] }[] = [
  {
    key: "drop",
    text: "If your investments fell 20% in a month, you would",
    answers: [
      { label: "Sell to stop the losses", points: 0 },
      { label: "Wait it out", points: 1 },
      { label: "Buy more while prices are low", points: 2 },
    ],
  },
  {
    key: "when",
    text: "You'll need most of this money in",
    answers: [
      { label: "Under 5 years", points: 0 },
      { label: "5 to 15 years", points: 1 },
      { label: "More than 15 years", points: 2 },
    ],
  },
  {
    key: "goal",
    text: "What matters more to you",
    answers: [
      { label: "Keeping what I have", points: 0 },
      { label: "A balance of both", points: 1 },
      { label: "Growing it, even with bigger swings", points: 2 },
    ],
  },
];

/** Profile from the answers' points (one per question), or null until all are answered. */
export function profileFrom(points: (number | null)[]): RiskProfile | null {
  if (points.length < QUESTIONS.length || points.some((p) => p === null)) return null;
  const total = points.reduce<number>((n, p) => n + (p ?? 0), 0);
  // A "sell" answer to a fall caps the profile at moderate: comfort matters more than horizon.
  if (points[0] === 0) return total <= 2 ? "conservative" : "moderate";
  return total <= 2 ? "conservative" : total <= 4 ? "moderate" : "aggressive";
}
