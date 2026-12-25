import type { ChartColumn, Most } from "$lib/chart/chart";
import type { Field, Part, ResultLine, ResultPart, Study } from "$lib/backend/study";
import { readPeriod } from "$lib/format/period";
import { fieldOf, withUnit } from "$lib/study/fields";
import type { Words } from "$lib/texts/index.svelte";
import { periodName, shortPeriodName } from "$lib/texts/periods";

/** The averages of the person and of the group over the periods where both have a number. */
export interface Totals {
  /** Names the periods. */
  readonly over: string;
  readonly own: string;
  readonly group: string;
  readonly difference: string;
  /** The difference as a part of the average of the group, when it means something. */
  readonly share: string | undefined;
}

/** One line of the table below a chart. */
export interface TableLine {
  readonly period: string;
  readonly own: string | undefined;
  /** Nothing when too few organizations had data. */
  readonly group:
    | {
        readonly average: string;
        readonly low: string;
        readonly high: string;
        readonly difference: string;
        readonly organizations: string;
      }
    | undefined;
}

/** One part of a result, ready for the screen. */
export interface PartView {
  readonly name: string;
  readonly unit: string;
  readonly groupName: string;
  /** How many organizations the visible periods have. */
  readonly organizations: string | undefined;
  readonly totals: Totals | undefined;
  readonly columns: readonly ChartColumn[];
  readonly lines: readonly TableLine[];
  /** Names of the periods with too few participants. */
  readonly hidden: readonly string[];
  readonly show: (value: number) => string;
}

const PERCENT = "%";

/** The name of a part, for example "Food, spend per customer". */
export const partName = ({ categories, field }: Part, study: Study): string =>
  [...categories, fieldOf(study, field)?.label ?? ""].join(", ");

/** The number of the group beside the one of the person. A study that only has the average of all rows uses that one. */
const averageOf = ({ group }: ResultLine): number | undefined =>
  (group?.by_organization ?? group?.all_rows)?.mean;

const mean = (values: readonly number[]): number =>
  values.reduce((sum, value) => sum + value, 0) / values.length;

function totalsOf(
  lines: readonly ResultLine[],
  field: Field | undefined,
  { t, format }: Words,
): Totals | undefined {
  const pairs = lines.flatMap((line) => {
    const group = averageOf(line);
    return line.own && group !== undefined ? [{ own: line.own.average, group }] : [];
  });
  const [first] = lines;
  if (!first || pairs.length === 0) return undefined;
  const [own, group] = [mean(pairs.map((pair) => pair.own)), mean(pairs.map((pair) => pair.group))];
  const unit = field?.unit ?? "";
  const decimals = field?.decimals ?? 0;
  const difference = own - group;
  // A share needs a scale that starts at zero, and a share of a percentage confuses.
  const hasShare = unit !== PERCENT && field !== undefined && field.min >= 0 && group > 0;
  const share = Math.round((Math.abs(difference) / group) * 100);
  const text = format.difference(difference, decimals);
  return {
    over: t.result.over[readPeriod(first.period).unit](pairs.length, format.count(pairs.length)),
    own: withUnit(format.number(own, decimals), unit),
    group: withUnit(format.number(group, decimals), unit),
    difference: unit === PERCENT ? t.result.points(text) : withUnit(text, unit),
    share: hasShare
      ? t.result.share(format.count(share), share === 0 ? 0 : Math.sign(difference))
      : undefined,
  };
}

/** The fewest and the most organizations of the visible periods. */
function organizationsOf(lines: readonly ResultLine[], { t, format }: Words): string | undefined {
  const counts = lines.flatMap(({ group }) => (group ? [group.organizations] : []));
  if (counts.length === 0) return undefined;
  const [least, most] = [Math.min(...counts), Math.max(...counts)];
  return least === most
    ? t.result.organizations(format.count(least))
    : t.result.organizationsFrom(format.count(least), format.count(most));
}

/** Prepares one part of a result for its chart and its table. */
export function partView({ part, lines }: ResultPart, study: Study, words: Words): PartView {
  const { t, format } = words;
  const field = fieldOf(study, part.field);
  const decimals = field?.decimals ?? 0;
  const show = (value: number): string => format.number(value, decimals);
  const isByOrganization = lines.some(({ group }) => group?.by_organization);
  return {
    name: partName(part, study),
    unit: field?.unit ?? "",
    groupName: isByOrganization ? t.result.group : t.result.rows,
    organizations: organizationsOf(lines, words),
    totals: totalsOf(lines, field, words),
    columns: lines.map((line) => ({
      key: line.period,
      name: periodName(line.period, words),
      tick: shortPeriodName(line.period, words),
      own: line.own?.average,
      group: averageOf(line),
      most: line.group?.most ?? undefined,
      note: line.group ? t.result.organizations(format.count(line.group.organizations)) : t.result.tooFew,
    })),
    lines: lines.map((line) => {
      const average = averageOf(line);
      const own = line.own?.average;
      const most: Most | null | undefined = line.group?.most;
      return {
        period: periodName(line.period, words),
        own: own === undefined ? undefined : show(own),
        group:
          line.group && average !== undefined
            ? {
                average: show(average),
                low: most ? show(most.low) : "",
                high: most ? show(most.high) : "",
                difference: own === undefined ? "" : format.difference(own - average, decimals),
                organizations: format.count(line.group.organizations),
              }
            : undefined,
      };
    }),
    hidden: lines.filter(({ group }) => !group).map(({ period }) => periodName(period, words)),
    show,
  };
}

/** Characters that a name of a file cannot have on every system. */
const REFUSED = /[\p{Cc}\\/:*?"<>|]+/gu;
const LONGEST_NAME = 80;

/** Makes a name for a CSV file from the title of a study. */
export function csvName(title: string, other: string): string {
  const name = title
    .replace(REFUSED, " ")
    .replace(/\s+/gu, " ")
    .trim()
    .replace(/^[.\s]+/u, "");
  return `${Array.from(name).slice(0, LONGEST_NAME).join("").trim() || other}.csv`;
}
