// Who needs marketplace cover before Medicare, and how old they are, in the first year
// someone in the household retires before 65.

export interface AcaPerson { birthDate: string; retireAge: number | string }

export function acaAges(people: AcaPerson[]): { year: number; ages: number[] } | null {
  const born = people
    .map((p) => ({ y: Number(/^(\d{4})-/.exec(p.birthDate ?? "")?.[1]), r: Number(p.retireAge) }))
    .filter((p) => Number.isFinite(p.y) && Number.isFinite(p.r) && p.y > 1900);
  const early = born.filter((p) => p.r < 65).map((p) => p.y + p.r);
  if (early.length === 0) return null;
  const year = Math.min(...early);
  // Everyone under 65 that year who has stopped work, or whose partner has (cover is shared).
  const ages = born.map((p) => year - p.y).filter((a) => a >= 0 && a < 65);
  return ages.length ? { year, ages } : null;
}
