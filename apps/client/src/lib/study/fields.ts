import type { Field, Study } from "$lib/backend/study";
import type { Words } from "$lib/texts/index.svelte";

const PERCENT = "%";

/** Writes a value with its unit. */
export const withUnit = (value: string, unit: string): string =>
  unit === PERCENT ? `${value}${unit}` : `${value} ${unit}`;

/** Lowest and highest value that a study accepts. The study has them in its smallest unit. */
export function limitsOf(field: Field, { format }: Words): readonly [low: string, high: string] {
  const show = (value: number): string => format.number(value / 10 ** field.decimals, field.decimals);
  return [show(field.min), show(field.max)];
}

export function fieldOf(study: Study, id: string): Field | undefined {
  return study.fields.find((field) => field.id === id);
}
