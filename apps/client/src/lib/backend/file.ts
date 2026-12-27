import {
  array,
  boolean,
  type Infer,
  integer,
  nullable,
  object,
  oneOf,
  pair,
  record,
  string,
  tagged,
  variant,
} from "./schema";
import { combine } from "./study";
import { identifier, period } from "./types";

const column = object({ name: nullable(string), number: integer });
/** A column of the file. Several columns can have the same name, so it also has a number. */
export type ColumnRef = Infer<typeof column>;

export const ENCODINGS = ["utf8", "utf16_le", "utf16_be", "windows1252", "cp850"] as const;
export type Encoding = (typeof ENCODINGS)[number];
const encoding = oneOf(...ENCODINGS);

export const DELIMITERS = ["tab", "semicolon", "pipe", "comma"] as const;
export type Delimiter = (typeof DELIMITERS)[number];
const delimiter = oneOf(...DELIMITERS);

const header = tagged("kind", ["none"], { line: object({ kind: oneOf("line"), line: integer }) });
export type Header = Infer<typeof header>;

const choices = object({
  encoding: nullable(encoding),
  delimiter: nullable(delimiter),
  sheet: nullable(string),
  header: nullable(header),
});
/** How to read the file. What is empty is a guess of the core. */
export type Choices = Infer<typeof choices>;

const order = oneOf("day_first", "month_first", "year_first");
export type DateOrder = Infer<typeof order>;

const dateSource = variant("kind", {
  column: object({ kind: oneOf("column"), column, order: nullable(order) }),
  parts: object({ kind: oneOf("parts"), year: column, month: column, day: nullable(column) }),
});
export type DateSource = Infer<typeof dateSource>;

const mark = oneOf("point", "comma");
export type Mark = Infer<typeof mark>;

const numberSource = tagged("kind", ["rows"], {
  column: object({
    kind: oneOf("column"),
    column,
    mark: nullable(mark),
    factor: string,
    dash: nullable(oneOf("zero", "missing")),
  }),
});
export type NumberSource = Infer<typeof numberSource>;

const segmentLink = variant("kind", {
  constant: object({ kind: oneOf("constant"), level: string }),
  column: object({ kind: oneOf("column"), column, texts: record(nullable(string)) }),
});
export type SegmentLink = Infer<typeof segmentLink>;

const keep = oneOf("keep", "leave_out");
export type Keep = Infer<typeof keep>;

const filter = object({ column, texts: record(keep) });
export type Filter = Infer<typeof filter>;

const mapping = object({
  choices,
  date: nullable(dateSource),
  fields: record(object({ source: numberSource, unit: string, meaning: string, combine })),
  segments: record(segmentLink),
  filters: array(filter),
  totals: nullable(keep),
  equal_rows: nullable(keep),
});
/** How the file is connected with the study. */
export type Mapping = Infer<typeof mapping>;

const format = variant("kind", {
  text: object({ kind: oneOf("text"), encoding, delimiter }),
  workbook: object({
    kind: oneOf("workbook"),
    sheet: string,
    sheets: array(object({ name: string, same_columns: boolean, is_known: boolean })),
    missing: nullable(string),
  }),
});
export type Format = Infer<typeof format>;

const example = object({ line: integer, text: string });
export type Example = Infer<typeof example>;
const days = object({ first: string, last: string });
export type Days = Infer<typeof days>;
const rows = object({ count: integer, of: integer, first: example });
export type Rows = Infer<typeof rows>;
const texts = array(pair(string, integer));

const finding = tagged("kind", ["month_columns", "no_date"], {
  wider_rows: object({ kind: oneOf("wider_rows"), rows }),
  extra_cells: object({ kind: oneOf("extra_cells"), rows }),
  short_rows: object({ kind: oneOf("short_rows"), rows }),
  other_sheet: object({ kind: oneOf("other_sheet"), expected: string, used: string }),
  similar_sheets: object({ kind: oneOf("similar_sheets"), sheets: array(string) }),
  unknown_sheets: object({ kind: oneOf("unknown_sheets"), sheets: array(string) }),
  no_source: object({ kind: oneOf("no_source"), target: string }),
  missing_column: object({ kind: oneOf("missing_column"), column }),
  same_column: object({ kind: oneOf("same_column"), column }),
  changed_field: object({ kind: oneOf("changed_field"), field: string }),
  unclear_numbers: object({ kind: oneOf("unclear_numbers"), field: string, example }),
  mixed_numbers: object({ kind: oneOf("mixed_numbers"), field: string, point: example, comma: example }),
  mixed_units: object({ kind: oneOf("mixed_units"), field: string, units: array(string) }),
  other_unit: object({ kind: oneOf("other_unit"), field: string, unit: string }),
  factor: object({ kind: oneOf("factor"), field: string, factor: string, largest: string }),
  changed_size: object({ kind: oneOf("changed_size"), field: string, is_larger: boolean, largest: string }),
  dashes: object({ kind: oneOf("dashes"), field: string, example }),
  not_numbers: object({ kind: oneOf("not_numbers"), field: string, rows }),
  missing_values: object({ kind: oneOf("missing_values"), field: string, count: integer, of: integer }),
  out_of_bounds: object({
    kind: oneOf("out_of_bounds"),
    field: string,
    count: integer,
    of: integer,
    smallest: string,
    largest: string,
  }),
  unclear_dates: object({ kind: oneOf("unclear_dates"), example }),
  mixed_dates: object({ kind: oneOf("mixed_dates"), one: example, other: example }),
  only_months: object({ kind: oneOf("only_months"), example }),
  number_dates: object({ kind: oneOf("number_dates"), days }),
  other_periods: object({ kind: oneOf("other_periods"), rows, is_doubtful: boolean }),
  without_date: object({ kind: oneOf("without_date"), rows }),
  totals: object({ kind: oneOf("totals"), rows, dated: integer }),
  maybe_totals: object({ kind: oneOf("maybe_totals"), rows }),
  cancelled: object({ kind: oneOf("cancelled"), column, rows }),
  equal_rows: object({ kind: oneOf("equal_rows"), rows }),
  unknown_texts: object({ kind: oneOf("unknown_texts"), segment: string, texts, count: integer }),
  unknown_filter_texts: object({ kind: oneOf("unknown_filter_texts"), column, texts, count: integer }),
  too_many_texts: object({ kind: oneOf("too_many_texts"), column }),
  no_rows: object({ kind: oneOf("no_rows"), days: nullable(days) }),
  too_many_rows: object({ kind: oneOf("too_many_rows"), count: integer, max: integer }),
  empty_periods: object({ kind: oneOf("empty_periods"), periods: array(period) }),
  partial_period: object({ kind: oneOf("partial_period"), period, empty: days }),
});
/** Something about the file that the person has to change, confirm or know. */
export type Finding = Infer<typeof finding>;

const findingView = object({
  finding,
  need: oneOf("change", "confirm", "nothing"),
  is_confirmed: boolean,
});
export type FindingView = Infer<typeof findingView>;

const report = object({
  rows: integer,
  used: integer,
  totals: integer,
  equal: integer,
  without_date: integer,
  filtered: integer,
  other_categories: integer,
  other_periods: integer,
  days: nullable(days),
  order: nullable(order),
  marks: record(mark),
});

export const file = object({
  study: identifier,
  revision: integer,
  name: string,
  format,
  header,
  columns: array(object({ column, examples: array(string) })),
  lines: array(object({ line: integer, cells: array(string) })),
  mapping,
  suggested: record(array(column)),
  dates: array(column),
  report,
  findings: array(findingView),
  is_ready: boolean,
});
/** The connection of a file as the core understands it. */
export type FileView = Infer<typeof file>;

/** One choice of the person about the file. */
export type Answer =
  | { readonly kind: "read"; readonly choices: Choices }
  | { readonly kind: "date"; readonly source: DateSource | null }
  | { readonly kind: "field"; readonly field: string; readonly source: NumberSource | null }
  | { readonly kind: "segment"; readonly segment: string; readonly source: SegmentLink | null }
  | { readonly kind: "filters"; readonly filters: readonly Filter[] }
  | { readonly kind: "totals" | "equal_rows"; readonly keep: Keep }
  | { readonly kind: "confirm"; readonly finding: Finding };
