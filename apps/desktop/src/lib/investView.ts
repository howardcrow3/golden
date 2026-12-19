// Headline tiles, mix and holding cards for the Investments screen (Design 2.0).
import type { AssetClass, Checkup, Holding, ReturnsReport } from "./api";
import { formatCents } from "./money";
import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

const whole = (c: number) => formatCents(c, { whole: true });
export const CLASS_NAME: Record<AssetClass, string> = { stock: "Stocks", bond: "Bonds", cash: "Cash", other: "Other" };
export const CLASS_COLOR: Record<AssetClass, string> = { stock: "#2f7fe0", bond: "#8a6fd6", cash: "#c99330", other: "#3fa4a8" };
const ORDER: AssetClass[] = ["stock", "bond", "cash", "other"];

/** Weighted yearly fee as a rate (0.0012 is 0.12%). */
export function averageFee(holdings: Holding[]): number {
  const total = holdings.reduce((s, h) => s + h.valueCents, 0);
  return total > 0 ? holdings.reduce((s, h) => s + h.valueCents * (h.expenseBp / 10000), 0) / total : 0;
}

/** Each asset class's share of the total, with the target when a check-up has one. */
export function mixRows(holdings: Holding[], checkup: Checkup | null): { class: AssetClass; share: number; target: number | null }[] {
  const total = holdings.reduce((s, h) => s + h.valueCents, 0);
  return ORDER.map((c) => {
    const share = total > 0 ? holdings.filter((h) => h.class === c).reduce((s, h) => s + h.valueCents, 0) / total : 0;
    const t = checkup?.mix.find((m) => m.class === c)?.target;
    return { class: c, share, target: t ?? null };
  }).filter((r) => r.share > 0 || (r.target ?? 0) > 0);
}

const pct = (r: number, digits = 0) => `${(r * 100).toFixed(digits)}%`;

/** Invested (the dark tile), last year's return, average fee and the stock share. */
export function investTiles(holdings: Holding[], returns: ReturnsReport | null, checkup: Checkup | null, risk: string): StatTile[] {
  if (!holdings.length) return [];
  const total = holdings.reduce((s, h) => s + h.valueCents, 0);
  const fee = averageFee(holdings);
  const last = [...(returns?.years ?? [])].sort((a, b) => b.year - a.year).find((y) => y.returnRate !== null);
  const stocks = mixRows(holdings, checkup).find((r) => r.class === "stock");
  const share = stocks?.share ?? 0;
  const gap = stocks?.target != null ? Math.round((share - stocks.target) * 100) : null;
  return [
    { key: "total", icon: "chart-line-up", inverse: true, value: whole(total), label: "Invested", note: `across ${holdings.length} ${holdings.length === 1 ? "holding" : "holdings"}` },
    last
      ? {
          key: "return", icon: last.returnRate! >= 0 ? "trend-up" : "trend-down", tone: last.returnRate! >= 0 ? "ok" : "danger",
          value: `${last.returnRate! >= 0 ? "+" : ""}${pct(last.returnRate!, 1)}`, label: `Return in ${last.year}`,
          note: `${last.gainCents >= 0 ? "+" : ""}${whole(last.gainCents)} after ${whole(last.addedCents)} added`, noteTone: last.gainCents >= 0 ? "ok" : "danger",
        }
      : { key: "return", icon: "trend-up", tone: "ok", value: "Not yet", label: "Yearly return", note: "Add a year's start and end below" },
    { key: "fee", icon: "percent", tone: "warn", value: pct(fee, 2), label: "Average fee", note: `${whole(total * fee)} a year` },
    {
      key: "stocks", icon: "chart-pie-slice", tone: "info", value: pct(share), label: "In stocks",
      note: gap === null ? "Run the check-up to compare" : gap === 0 ? `on your ${risk} target` : `${Math.abs(gap)} pts ${gap > 0 ? "over" : "under"} your ${risk} target`,
      noteTone: gap !== null && Math.abs(gap) >= 5 ? "warn" : undefined,
    },
  ];
}

export type HoldingCard = CardItem & { holding: Holding; code: string };

/** A short code for the medallion: the ticker, or the name's initials. */
export function codeOf(h: Holding): string {
  if (h.ticker) return h.ticker.toUpperCase().slice(0, 5);
  if (h.class === "cash") return "Cash";
  return h.name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0]!.toUpperCase()).join("");
}

/** Holdings by type (stocks, bonds, cash, other), biggest first. */
export function holdingGroups(holdings: Holding[]): CardGroup<HoldingCard>[] {
  const total = holdings.reduce((s, h) => s + h.valueCents, 0);
  return ORDER.map((c) => {
    const items = holdings.filter((h) => h.class === c).sort((a, b) => b.valueCents - a.valueCents);
    const sum = items.reduce((s, h) => s + h.valueCents, 0);
    return {
      key: c, title: CLASS_NAME[c], color: CLASS_COLOR[c], total: whole(sum), note: total > 0 ? `${pct(sum / total)} of the total` : undefined,
      items: items.map((h): HoldingCard => {
        const details = [];
        if (h.shares != null) details.push(`${h.shares} shares`);
        details.push(h.expenseBp > 0 ? `${(h.expenseBp / 100).toFixed(2)}% fee` : "no fee");
        if (h.singleStock) details.push("One company");
        return {
          key: h.name, title: h.name, holding: h, code: codeOf(h), details,
          amount: whole(h.valueCents), amountNote: total > 0 ? `${pct(h.valueCents / total, 1)} of the total` : undefined,
          chip: h.singleStock && total > 0 && h.valueCents / total > 0.05 ? { label: "Large", tone: "warn" } : undefined,
        };
      }),
    };
  }).filter((g) => g.items.length);
}
