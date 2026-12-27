import type { ColumnRef, DateOrder, Example, FileView, Finding, FindingView, Rows } from "$lib/backend/file";
import type { Study } from "$lib/backend/study";
import { fieldOf, limitsOf, withUnit } from "$lib/study/fields";
import type { Words } from "$lib/texts/index.svelte";
import { periodName } from "$lib/texts/periods";
import { columnName, isSameColumn } from "./columns";

/** Where the page shows a finding: beside what the person can change about it. */
export type Place = "reading" | "date" | "rows" | `field:${string}` | `segment:${string}`;

/** The last place that uses a column. For two uses of the same column, the person sees both when they get there. */
function placeOfColumn(column: ColumnRef, { mapping }: FileView): Place {
  const fields = Object.entries(mapping.fields).filter(
    ([, { source }]) => source.kind === "column" && isSameColumn(source.column, column),
  );
  const segments = Object.entries(mapping.segments).filter(
    ([, source]) => source.kind === "column" && isSameColumn(source.column, column),
  );
  const field = fields.at(-1)?.[0];
  const segment = segments.at(-1)?.[0];
  if (field !== undefined) return `field:${field}`;
  if (segment !== undefined) return `segment:${segment}`;
  return mapping.filters.some((filter) => isSameColumn(filter.column, column)) ? "rows" : "date";
}

export function placeOf(finding: Finding, study: Study, file: FileView): Place {
  if ("field" in finding) return `field:${finding.field}`;
  switch (finding.kind) {
    case "month_columns":
    case "wider_rows":
    case "extra_cells":
    case "short_rows":
    case "other_sheet":
    case "similar_sheets":
    case "unknown_sheets":
      return "reading";
    case "no_date":
    case "unclear_dates":
    case "mixed_dates":
    case "only_months":
    case "number_dates":
    case "without_date":
      return "date";
    case "no_source":
      return fieldOf(study, finding.target) ? `field:${finding.target}` : `segment:${finding.target}`;
    case "unknown_texts":
      return `segment:${finding.segment}`;
    case "missing_column":
    case "same_column":
    case "too_many_texts":
      return placeOfColumn(finding.column, file);
    default:
      return "rows";
  }
}

const NEEDS = ["change", "confirm", "nothing"] as const;

/** Whether the finding still waits for the person. */
export const isOpen = ({ need, is_confirmed }: FindingView): boolean => need !== "nothing" && !is_confirmed;

/** The findings of one place. The ones that wait for an answer come first. */
export function findingsAt(place: Place, study: Study, file: FileView): readonly FindingView[] {
  const rank = (view: FindingView): number =>
    NEEDS.indexOf(view.need) + (view.is_confirmed ? NEEDS.length : 0);
  return file.findings
    .filter(({ finding }) => placeOf(finding, study, file) === place)
    .toSorted((one, other) => rank(one) - rank(other));
}

/** A number such as `1.234`, where the mark can separate thousands or decimals. */
const DOUBTFUL = /^\D*\d{1,3}[.,]\d{3}\D*$/u;

/** Whether a person can say what separates the decimals. The file itself already proves two different marks otherwise. */
export const canChooseMark = (point: Example, comma: Example): boolean =>
  DOUBTFUL.test(point.text) && DOUBTFUL.test(comma.text);

const FOUR_DIGITS = /\d{4}/u;

/** The orders that a date can have. A year with four digits shows its own place. */
export const ordersOf = ({ text }: Example): readonly DateOrder[] =>
  FOUR_DIGITS.test(text) ? ["day_first", "month_first"] : ["day_first", "month_first", "year_first"];

/** Says a finding in words, with an example of the file. */
export function findingSentence(finding: Finding, study: Study, file: FileView, words: Words): string {
  const { t, format } = words;
  const texts = t.file.findings;
  const at = ({ line, text }: Example): string => t.file.example(format.count(line), text);
  const some = ({ count, of, first }: Rows): string =>
    t.file.some(format.count(count), format.count(of), at(first));
  const range = ({ first, last }: { readonly first: string; readonly last: string }): string =>
    t.file.range(format.date(first), format.date(last));
  const field = "field" in finding ? fieldOf(study, finding.field) : undefined;
  const name = (column: ColumnRef): string => columnName(column, file, words);

  switch (finding.kind) {
    case "month_columns":
    case "no_date":
    case "no_source":
    case "changed_field":
    case "unknown_texts":
    case "unknown_filter_texts":
      return texts[finding.kind];
    case "wider_rows":
    case "extra_cells":
    case "short_rows":
    case "not_numbers":
    case "other_periods":
    case "without_date":
    case "totals":
    case "maybe_totals":
    case "equal_rows":
      return texts[finding.kind](some(finding.rows));
    case "other_sheet":
      return texts.other_sheet(finding.expected, finding.used);
    case "similar_sheets":
    case "unknown_sheets":
      return texts[finding.kind](format.list(finding.sheets));
    case "missing_column":
    case "same_column":
    case "too_many_texts":
      return texts[finding.kind](name(finding.column));
    case "unclear_numbers":
    case "dashes":
    case "unclear_dates":
    case "only_months":
      return texts[finding.kind](at(finding.example));
    case "mixed_numbers":
      return (canChooseMark(finding.point, finding.comma) ? texts.unclear_marks : texts.mixed_numbers)(
        at(finding.point),
        at(finding.comma),
      );
    case "mixed_units":
      return texts.mixed_units(format.list(finding.units));
    case "other_unit":
      return texts.other_unit(finding.unit, field?.unit ?? "");
    case "factor":
      return texts.factor(finding.factor, format.decimal(finding.largest));
    case "changed_size":
      return (finding.is_larger ? texts.larger : texts.smaller)(format.decimal(finding.largest));
    case "missing_values":
      return texts.missing_values(format.count(finding.count), format.count(finding.of));
    case "out_of_bounds": {
      const [low, high] = field ? limitsOf(field, words) : ["", ""];
      return texts.out_of_bounds(
        format.count(finding.count),
        format.count(finding.of),
        t.file.range(low, withUnit(high, field?.unit ?? "")),
        t.file.range(format.decimal(finding.smallest), format.decimal(finding.largest)),
      );
    }
    case "mixed_dates":
      return texts.mixed_dates(at(finding.one), at(finding.other));
    case "number_dates":
      return texts.number_dates(range(finding.days));
    case "cancelled":
      return texts.cancelled(name(finding.column), some(finding.rows));
    case "no_rows":
      return finding.days ? texts.no_rows_between(range(finding.days)) : texts.no_rows;
    case "too_many_rows":
      return texts.too_many_rows(format.count(finding.count), format.count(finding.max));
    case "empty_periods":
      return texts.empty_periods(format.list(finding.periods.map((period) => periodName(period, words))));
    case "partial_period":
      return texts.partial_period(periodName(finding.period, words), range(finding.empty));
  }
}
