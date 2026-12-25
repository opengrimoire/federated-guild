import type { NumbersPart, Study, Sums } from "$lib/backend/study";
import type { Words } from "$lib/texts/index.svelte";
import { periodName } from "$lib/texts/periods";
import { averageDecimals, fieldOf } from "./fields";

/** The numbers of one part as a table that a person can read. */
export interface NumbersTable {
  readonly name: string;
  readonly unit: string;
  readonly columns: readonly string[];
  readonly lines: readonly {
    readonly period: string;
    /** One text for each column, or nothing when no number is here. */
    readonly cells: readonly string[] | undefined;
    /** What the others know of a period without a number. */
    readonly note: string;
  }[];
}

/** Writes every number of a part that leaves or left this computer. */
export function numbersTable({ part, lines }: NumbersPart, study: Study, words: Words): NumbersTable {
  const { t, format } = words;
  const names = t.study.columns;
  const field = fieldOf(study, part.field);
  const cells = (pair: Sums, decimals: number): readonly string[] =>
    pair ? [format.number(pair.sum, decimals), format.number(pair.squares, decimals)] : [];
  const values = lines.map((line) => (line.has_data ? line.values : null));
  const hasRows = values.some((line) => line?.all_rows);
  const hasAverage = values.some((line) => line?.by_organization);
  return {
    name: [...part.categories, field?.label ?? ""].join(", "),
    unit: field?.unit ?? "",
    columns: [
      t.study.units[study.row],
      ...(hasRows ? [names.sum, names.squares] : []),
      ...(hasAverage ? [names.average, names.average_square] : []),
    ],
    lines: lines.map(({ period, has_data }, index) => {
      const line = values[index];
      // The first sum says that there is data. The numbers go only with enough organizations.
      const note = has_data ? t.study.onlyCounted : t.study.noData;
      return {
        period: periodName(period, words),
        note,
        cells: line
          ? [
              format.count(line.rows),
              ...cells(line.all_rows, field?.decimals ?? 0),
              ...cells(line.by_organization, averageDecimals(field)),
            ]
          : undefined,
      };
    }),
  };
}
