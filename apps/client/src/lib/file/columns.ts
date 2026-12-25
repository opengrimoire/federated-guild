import type { ColumnRef, FileView } from "$lib/backend/file";
import type { Option } from "$lib/parts/options";
import type { Words } from "$lib/texts/index.svelte";

/** A text that is different for each column of a file. */
export const keyOf = ({ name, number }: ColumnRef): string => JSON.stringify([name, number]);

export const isSameColumn = (one: ColumnRef, other: ColumnRef): boolean => keyOf(one) === keyOf(other);

/** The name of a column as a person finds it in the file. */
export function columnName({ name, number }: ColumnRef, file: FileView, { t, format }: Words): string {
  if (name === null) return t.file.unnamed(format.count(number));
  const isRepeated = file.columns.filter(({ column }) => column.name === name).length > 1;
  return isRepeated ? t.file.repeated(name, format.count(number)) : name;
}

/** The columns of a file as options, with the ones that fit best first. */
export function columnOptions(
  file: FileView,
  best: readonly ColumnRef[],
  words: Words,
): readonly Option<string>[] {
  const rest = file.columns
    .map(({ column }) => column)
    .filter((column) => !best.some((known) => isSameColumn(known, column)));
  return [...best, ...rest].map((column) => ({
    value: keyOf(column),
    label: columnName(column, file, words),
  }));
}

export function columnOf(file: FileView, key: string): ColumnRef | undefined {
  return file.columns.find(({ column }) => keyOf(column) === key)?.column;
}

/** Some values of a column, to recognize it. */
export function examplesOf(file: FileView, column: ColumnRef): string {
  const examples = file.columns.find((known) => isSameColumn(known.column, column))?.examples ?? [];
  return examples.join(" · ");
}
