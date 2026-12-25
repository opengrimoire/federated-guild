import type { NumbersPart, Study } from "$lib/backend/study";
import type { Words } from "$lib/texts/index.svelte";
import { periodName } from "$lib/texts/periods";
import { fieldOf } from "./fields";

/** The numbers of one part as a table that a person can read. */
export interface NumbersTable {
  readonly name: string;
  readonly unit: string;
  readonly columns: readonly string[];
  readonly lines: readonly {
    readonly period: string;
    /** One text for each column, or nothing when the organization has no data. */
    readonly cells: readonly string[] | undefined;
  }[];
}

/** Writes every number of a part that leaves or left this computer. */
export function numbersTable({ part, lines }: NumbersPart, study: Study, words: Words): NumbersTable {
  const { t, format } = words;
  const names = t.study.columns;
  const field = fieldOf(study, part.field);
  const show = (value: number): string => format.number(value, field?.decimals ?? 0);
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
    lines: lines.map(({ period }, index) => {
      const line = values[index];
      const pairs = [hasRows && line?.all_rows, hasAverage && line?.by_organization];
      return {
        period: periodName(period, words),
        cells: line
          ? [
              format.count(line.rows),
              ...pairs.flatMap((pair) => (pair ? [show(pair.sum), show(pair.squares)] : [])),
            ]
          : undefined,
      };
    }),
  };
}
