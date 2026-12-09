// One line on how a linked bank is doing: when it last synced and what to do if it isn't.
import type { BankItem } from "./api";

export type HealthLevel = "ok" | "warn" | "bad";

const STALE_DAYS = 7;

function daysBetween(a: string, b: string): number {
  return Math.round((Date.parse(`${b}T00:00:00Z`) - Date.parse(`${a}T00:00:00Z`)) / 86_400_000);
}

function when(day: string, today: string): string {
  const n = daysBetween(day, today);
  if (n <= 0) return "today";
  if (n === 1) return "yesterday";
  return `${n} days ago`;
}

export function bankHealth(i: BankItem, today: string): { level: HealthLevel; text: string } {
  const last = i.lastSynced ? `Last synced ${when(i.lastSynced, today)}.` : "Not synced yet.";
  if (i.status === "login_required") return { level: "bad", text: `Needs you to sign in again. ${last}` };
  if (i.status === "paused") return { level: "ok", text: `Paused. ${last}` };
  if (i.lastError) return { level: "bad", text: `The last sync failed: ${i.lastError} ${last}` };
  if (i.lastSynced && daysBetween(i.lastSynced, today) > STALE_DAYS) {
    return { level: "warn", text: `${last} Press Sync now to catch up.` };
  }
  return { level: "ok", text: last };
}
