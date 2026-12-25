import { readPeriod } from "$lib/format/period";
import type { Words } from "./index.svelte";

/** The name of a period, for example "March 2025". */
export function periodName(period: string, { t, format }: Words): string {
  const { unit, year, place } = readPeriod(period);
  if (unit === "year") return String(year);
  return unit === "quarter" ? t.quarter(String(place + 1), String(year)) : format.month(year, place);
}

/** The short name of a period, for the axis of a chart. */
export function shortPeriodName(period: string, words: Words): string {
  const { unit, year, place } = readPeriod(period);
  return unit === "month" ? words.format.shortMonth(year, place) : periodName(period, words);
}
