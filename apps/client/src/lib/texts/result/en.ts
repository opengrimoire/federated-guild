import type { ResultWords, RowUnit } from "$lib/backend/study";
import type { PeriodUnit } from "$lib/format/period";

/** English texts of the result of a study. */
export const result = {
  title: "Result",
  you: "You",
  group: "Average of the group",
  /** The average that does not look at the organizations. */
  all: {
    record: "Average of all rows",
    day: "Average of all days",
    week: "Average of all weeks",
    month: "Average of all months",
  } satisfies Record<RowUnit, string>,
  most: "Most organizations",
  mostHelp: "how is it calculated?",
  mostNote:
    "The group average is the average of the averages of the organizations, so a large one does not count more. An organization counts in a part only when it has enough data there. The colored band goes one standard deviation below and above it. Usually, about two of every three organizations are inside.",
  range: (low: string, high: string): string => `${low} to ${high}`,
  difference: "Your difference",
  share: (percent: string, sign: number): string =>
    sign === 0 ? "about the same" : `${percent}% ${sign > 0 ? "more" : "less"}`,
  points: (value: string): string => `${value} percentage points`,
  over: {
    month: (count: number, text: string): string =>
      count === 1 ? "For the only month with both numbers" : `For the ${text} months with both numbers`,
    quarter: (count: number, text: string): string =>
      count === 1 ? "For the only quarter with both numbers" : `For the ${text} quarters with both numbers`,
    year: (count: number, text: string): string =>
      count === 1 ? "For the only year with both numbers" : `For the ${text} years with both numbers`,
  } satisfies Record<PeriodUnit, unknown>,
  side: (sign: number, some: string | undefined): string =>
    `You are ${sign > 0 ? "higher" : "lower"} in ${some ?? "all"} of them.`,
  far: "With a difference this large, check that your column means the same as in the study.",
  organizations: (count: string): string => `${count} organizations`,
  organizationsFrom: (least: string, most: string): string => `${least} to ${most} organizations`,
  tooFew: "Too few participants",
  tooFewIn: (periods: string): string => `Too few participants: ${periods}`,
  hiddenParts: (count: number, text: string): string =>
    count === 1 ? "1 part has too few participants" : `${text} parts have too few participants`,
  others: "Parts without your numbers",
  noOwn: "This result has no number of your organization.",
  noOwnHere: "You have no number here",
  table: "Table",
  columns: {
    period: "Time",
    own: "You",
    group: "Group",
    low: "Most organizations from",
    high: "to",
    difference: "Your difference",
    organizations: "Organizations",
  },
  fileName: "Result",
  file: {
    period: "Time",
    measure: "Number",
    unit: "Unit",
    organizations: "Organizations",
    by_organization: "Average of the group",
    deviation: "Standard deviation between organizations",
    own: "Your average",
    difference: "Your difference",
  } satisfies Omit<ResultWords, "rows" | "own_rows" | "all_rows">,
  fileRows: {
    record: { rows: "Rows of the group", own_rows: "Your rows" },
    day: { rows: "Days of the group", own_rows: "Your days" },
    week: { rows: "Weeks of the group", own_rows: "Your weeks" },
    month: { rows: "Months of the group", own_rows: "Your months" },
  } satisfies Record<RowUnit, Pick<ResultWords, "rows" | "own_rows">>,
};

export type ResultTexts = typeof result;
