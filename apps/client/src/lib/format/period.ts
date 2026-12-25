export const PERIOD_UNITS = ["month", "quarter", "year"] as const;
/** Length of a period. */
export type PeriodUnit = (typeof PERIOD_UNITS)[number];

const PER_YEAR = { month: 12, quarter: 4, year: 1 } as const satisfies Record<PeriodUnit, number>;

/** A period as its year and its place in the year, from 0. */
export interface PeriodParts {
  readonly unit: PeriodUnit;
  readonly year: number;
  readonly place: number;
}

/** Reads a period such as `2025-03`, `2025-Q1` or `2025`. The core already checked its form. */
export function readPeriod(text: string): PeriodParts {
  const [year = "", place] = text.split("-");
  if (place === undefined) return { unit: "year", year: Number(year), place: 0 };
  return place.startsWith("Q")
    ? { unit: "quarter", year: Number(year), place: Number(place.slice(1)) - 1 }
    : { unit: "month", year: Number(year), place: Number(place) - 1 };
}

function writePeriod({ unit, year, place }: PeriodParts): string {
  const start = String(year).padStart(4, "0");
  if (unit === "year") return start;
  return unit === "quarter"
    ? `${start}-Q${String(place + 1)}`
    : `${start}-${String(place + 1).padStart(2, "0")}`;
}

/** Returns the period that is a number of periods later, or earlier with a negative number. */
export function movePeriod(text: string, distance: number): string {
  const { unit, year, place } = readPeriod(text);
  const count = PER_YEAR[unit];
  const position = year * count + place + distance;
  const newYear = Math.floor(position / count);
  return writePeriod({ unit, year: newYear, place: position - newYear * count });
}

/** Returns the period of another length that has the first month of this one, or its last month. */
export function changeUnit(text: string, unit: PeriodUnit, side: "first" | "last"): string {
  const from = readPeriod(text);
  const months = PER_YEAR.month / PER_YEAR[from.unit];
  const month = from.place * months + (side === "first" ? 0 : months - 1);
  return writePeriod({ unit, year: from.year, place: Math.floor((month * PER_YEAR[unit]) / PER_YEAR.month) });
}

/** Returns all periods from the first to the last. It is empty when they are in the wrong order. */
export function periodsBetween(first: string, last: string): string[] {
  const position = (text: string): number => {
    const { unit, year, place } = readPeriod(text);
    return year * PER_YEAR[unit] + place;
  };
  const length = Math.max(position(last) - position(first) + 1, 0);
  return Array.from({ length }, (_, index) => movePeriod(first, index));
}
