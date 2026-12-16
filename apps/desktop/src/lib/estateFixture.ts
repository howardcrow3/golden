// A worked estate for tests and screenshots: about the size of the reference picture.
import type { EstateLink, EstateView } from "./api";

const M = 100_000_000; // a million dollars in cents
const K = 100_000; // a thousand dollars in cents

export function sampleEstate(): EstateView {
  const links: EstateLink[] = [
    { from: "deferred", to: "charity", cents: 863 * K },
    { from: "deferred", to: "heirIncomeTax", cents: 460 * K },
    { from: "deferred", to: "heirs", cents: 1_467 * K },
    { from: "taxable", to: "admin", cents: 21 * K },
    { from: "taxable", to: "heirs", cents: 1_029 * K },
    { from: "real", to: "selling", cents: 25 * K },
    { from: "real", to: "admin", cents: 9 * K },
    { from: "real", to: "heirs", cents: 378 * K },
    { from: "cash", to: "debts", cents: 7 * K },
    { from: "cash", to: "finalReturn", cents: 7 * K },
    { from: "cash", to: "admin", cents: 13 * K },
    { from: "cash", to: "heirs", cents: 33 * K },
  ];
  const heirs = 1_467 * K + 1_029 * K + 378 * K + 33 * K;
  return {
    year: 2071,
    age: 95,
    firstYear: 2026,
    lastYear: 2071,
    firstAge: 45,
    heirsFromFamily: true,
    hasHome: true,
    couple: true,
    children: [
      { id: "n1", name: "Nora", relation: "child" },
      { id: "l1", name: "Leo", relation: "child" },
    ],
    settings: {
      heirs: [
        { childId: "n1", name: "Nora", shareBp: 5000, relation: "child" },
        { childId: "l1", name: "Leo", shareBp: 5000, relation: "child" },
      ],
      charityBp: 2000,
      keepHome: false,
    },
    report: {
      year: 2071,
      state: "TX",
      grossCents: 2.79 * M + 1.05 * M + 412 * K + 60 * K,
      assets: [2.79 * M, 1.05 * M, 0, 412 * K, 60 * K],
      debtsCents: 7 * K,
      finalReturnCents: 7 * K,
      adminCents: 43 * K,
      sellingCents: 25 * K,
      charityCents: 863 * K,
      charityFromDeferredCents: 863 * K,
      givingTaxSavedCents: 207 * K,
      federalExemptionCents: 30 * M,
      federalTaxCents: 0,
      stateTaxCents: 0,
      stateCliff: false,
      inheritanceTaxCents: 0,
      heirIncomeTaxCents: 460 * K,
      dragCents: 460 * K + 43 * K + 25 * K + 7 * K + 7 * K,
      heirsCents: heirs,
      netLegacyCents: heirs + 863 * K,
      heirsShareOfIntended: 0.84,
      stepUpGainCents: 420 * K,
      rothToHeirsCents: 0,
      heirs: [
        { name: "Nora", shareBp: 5000, inheritedCents: 1_683_500 * 100, inheritanceTaxCents: 0, incomeTaxCents: 230 * K, netCents: heirs / 2, iraPerYearCents: 96_350 * 100 },
        { name: "Leo", shareBp: 5000, inheritedCents: 1_683_500 * 100, inheritanceTaxCents: 0, incomeTaxCents: 230 * K, netCents: heirs / 2, iraPerYearCents: 96_350 * 100 },
      ],
      links,
      notes: ["A surviving spouse, a minor child or a disabled heir can stretch an inherited IRA past ten years; the report assumes the ten-year rule."],
    },
  };
}
