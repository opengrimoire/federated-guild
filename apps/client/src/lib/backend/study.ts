import {
  array,
  boolean,
  type Infer,
  integer,
  nullable,
  number,
  object,
  oneOf,
  type Schema,
  string,
  text,
  variant,
} from "./schema";
import { studyLine } from "./types";

/** A month, a quarter or a year. */
export const period = text(/^\d{4}(?:-(?:0[1-9]|1[0-2]|Q[1-4]))?$/u, "a period");

export const COMBINES = ["sum", "mean"] as const;
/** How several rows of the same day, week or month become one. */
export type Combine = (typeof COMBINES)[number];
export const combine = oneOf(...COMBINES);

export const ROWS = ["record", "day", "week", "month"] as const;
/** What one row of the study is. */
export type RowUnit = (typeof ROWS)[number];
export const rowUnit = oneOf(...ROWS);

const field = object({
  id: string,
  label: string,
  meaning: string,
  unit: string,
  decimals: integer,
  min: integer,
  max: integer,
  combine,
  commercial: boolean,
});
export type Field = Infer<typeof field>;

const segment = object({
  id: string,
  label: string,
  levels: array(object({ id: string, label: string })),
});
export type Segment = Infer<typeof segment>;

const statistic = object({ kind: oneOf("rows", "organizations") });

/** The app does not offer models, so the interface only needs to know that a study has one. */
const model: Schema<{ readonly kind: "regression" }> = () => ({ kind: "regression" });

const content = object({
  format: integer,
  title: string,
  purpose: string,
  row: rowUnit,
  first_period: period,
  last_period: period,
  fields: array(field),
  segments: array(segment),
  analysis: variant("kind", {
    benchmark: object({
      kind: oneOf("benchmark"),
      measures: array(object({ field: string, statistics: array(statistic) })),
    }),
    regression: model,
  }),
  rules: object({ min_organizations: integer, min_rows: integer, min_group: integer, max_rows: integer }),
});
/** The definition that each organization approves. */
export type Study = Infer<typeof content>;

export const EXPOSURES = [
  "others_together",
  "participation",
  "counts",
  "rows",
  "large_member",
  "member_list",
  "helpers",
] as const;
/** What the others can still find out. */
export type Exposure = (typeof EXPOSURES)[number];

const sum = oneOf("counts", "values");
const attempt = oneOf("first", "second");

const work = object({
  sum,
  attempt,
  exchange: oneOf("share", "contribute", "confirm", "reveal"),
  seconds_left: integer,
});
/** How far the computers are. */
export type Work = Infer<typeof work>;

export const study = object({
  line: studyLine,
  group_name: string,
  server: string,
  content,
  definition: string,
  asked: nullable(array(string)),
  participants: nullable(array(string)),
  approved: nullable(integer),
  exposures: array(oneOf(...EXPOSURES)),
  work: nullable(work),
  sent: array(object({ sum, attempt, moment: integer, count: integer })),
});
/** Everything about one study, except its numbers. */
export type StudyPage = Infer<typeof study>;

const part = object({ categories: array(string), field: string });
/** One field in one combination of categories. */
export type Part = Infer<typeof part>;

const sums = nullable(object({ sum: number, squares: number }));

const numbersPart = object({
  part,
  has_data: boolean,
  lines: array(
    object({
      period,
      has_data: boolean,
      values: nullable(object({ has_data: boolean, rows: integer, all_rows: sums, by_organization: sums })),
    }),
  ),
});
export type NumbersPart = Infer<typeof numbersPart>;

export const numbers = object({ parts: array(numbersPart), total: integer, with_data: integer });
/** Numbers that leave or left this computer, before their protection. */
export type NumbersPage = Infer<typeof numbers>;

const spread = nullable(object({ mean: number, deviation: nullable(number) }));

const resultLine = object({
  period,
  group: nullable(
    object({ organizations: integer, rows: integer, all_rows: spread, by_organization: spread }),
  ),
  own: nullable(object({ rows: integer, average: number })),
});
export type ResultLine = Infer<typeof resultLine>;

const resultPart = object({ part, lines: array(resultLine) });
export type ResultPart = Infer<typeof resultPart>;

export const result = object({
  parts: array(resultPart),
  total: integer,
  hidden: array(part),
  ranges: array(object({ field: string, low: number, high: number })),
});
/** The numbers of the group beside the numbers of the person. */
export type ResultPage = Infer<typeof result>;

/** Names of the columns in the exported result. */
export interface ResultWords {
  readonly period: string;
  readonly measure: string;
  readonly unit: string;
  readonly organizations: string;
  readonly rows: string;
  readonly all_rows: string;
  readonly by_organization: string;
  readonly deviation: string;
  readonly own: string;
  readonly own_rows: string;
}

/** Names of the columns in the exported record of what left. */
export interface NumbersWords {
  readonly study: string;
  readonly period: string;
  readonly measure: string;
  readonly unit: string;
  readonly counted: string;
  readonly has_data: string;
  readonly rows: string;
  readonly sum: string;
  readonly squares: string;
  readonly average: string;
  readonly average_square: string;
}
