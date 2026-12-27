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

/** Decimals of an average. An average of whole numbers, such as rooms, also needs one. */
export const averageDecimals = (field: Field | undefined): number => Math.max(1, field?.decimals ?? 0);

export function fieldOf(study: Study, id: string): Field | undefined {
  return study.fields.find((field) => field.id === id);
}
