import type {
  NumbersPage,
  NumbersPart,
  Part,
  ResultLine,
  ResultPage,
  ResultPart,
  Study,
  StudyPage,
} from "../study";
import type { StudyLine } from "../types";
import { groups, now, SHOPS } from "./groups";

const HOUR = 60 * 60;
const DECIMALS = 2;

const MONTHS = Array.from({ length: 12 }, (_, month) => `2025-${String(month + 1).padStart(2, "0")}`);

const LEVELS = [
  { id: "food", label: "Alimentos y bebidas" },
  { id: "crafts", label: "Artesanías" },
  { id: "clothes", label: "Ropa y accesorios" },
];

/** Too few shops of this type are in the group, so no month shows a number. */
const ALONE = { id: "jewels", label: "Joyería" };

const FIELD = {
  id: "spend",
  label: "Gasto por cliente",
  meaning: "El ticket promedio del día, con impuestos",
  unit: "MXN",
  decimals: DECIMALS,
  min: 0,
  max: 500_000,
  combine: "mean",
  commercial: true,
} as const;

const content: Study = {
  format: 1,
  title: "¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?",
  purpose: "Saber si las tiendas del centro venden más a cada cliente en los meses de fiesta.",
  row: "day",
  first_period: "2025-01",
  last_period: "2025-12",
  fields: [FIELD],
  segments: [{ id: "kind", label: "Tipo de tienda", levels: [...LEVELS, ALONE] }],
  analysis: {
    kind: "benchmark",
    measures: [{ field: FIELD.id, statistics: [{ kind: "organizations" }, { kind: "rows" }] }],
  },
  rules: { min_organizations: 5, min_rows: 3, min_group: 20, max_rows: 366 },
};

export function studyPage(line: StudyLine): StudyPage {
  const group = groups.find(({ id }) => id === line.group);
  const isMember = group?.membership === "member";
  const study = { ...content, title: line.title };
  const left = line.sent;
  return {
    line,
    group_name: group?.name ?? "",
    server: group?.server ?? "",
    content: study,
    definition: JSON.stringify(study),
    asked: isMember ? SHOPS : null,
    participants: isMember && line.participants !== null ? SHOPS : null,
    approved: ["approved", "running", "done"].includes(line.situation.state) ? now - 13 * 24 * HOUR : null,
    exposures: [
      "others_together",
      "member_list",
      "counts",
      "rows",
      "large_member",
      "participation",
      "helpers",
    ],
    sent:
      left === null
        ? []
        : [
            { sum: "counts", attempt: "first", moment: left - 2 * HOUR, count: 36 },
            { sum: "values", attempt: "first", moment: left, count: 72 },
          ],
  };
}

/** The shop of the examples sells food, and closed in September. */
const OWN_LEVEL = 0;
const CLOSED = 8;

const partOf = (level: { readonly label: string }): Part => ({ categories: [level.label], field: FIELD.id });

/** A year with more spend in July and December. */
const season = (month: number): number =>
  1 + 0.18 * Math.exp(-((month - 6) ** 2) / 2) + 0.3 * Math.exp(-((month - 11) ** 2) / 1.5);

const cents = (value: number): number => Math.round(value * 100) / 100;

const parts: readonly NumbersPart[] = LEVELS.map((level, index) => ({
  part: partOf(level),
  has_data: index === OWN_LEVEL,
  lines: MONTHS.map((period, month) => {
    const has_data = index === OWN_LEVEL && month !== CLOSED;
    const rows = has_data ? 26 - (month % 3) : 0;
    const mean = has_data ? cents(182 * season(month)) : 0;
    const sums = { sum: cents(mean * rows), squares: cents(mean * mean * rows * 1.04) };
    return {
      period,
      has_data,
      values: { has_data, rows, all_rows: sums, by_organization: { sum: mean, squares: cents(mean * mean) } },
    };
  }),
}));

export const numbersPage: NumbersPage = {
  parts,
  total: parts.length,
  with_data: parts.filter((part) => part.has_data).length,
};

/** March had too few organizations with data, so only the first sum of this shop left. */
const WITHHELD = 2;
export const sentPage: NumbersPage = {
  ...numbersPage,
  parts: parts.map((part) => ({
    ...part,
    lines: part.lines.map((line, month) => (month === WITHHELD ? { ...line, values: null } : line)),
  })),
};

const TYPICAL = [214, 388, 455];
/** How different the shops are, as a part of their average. */
const SPREAD = 0.22;
/** Only four shops of clothes had data at the start of the year. */
const HIDDEN = [0, 1];

const resultParts: readonly ResultPart[] = LEVELS.map((level, index) => ({
  part: partOf(level),
  lines: MONTHS.map((period, month): ResultLine => {
    const typical = (TYPICAL[index] ?? 0) * season(month);
    const own = parts[index]?.lines[month];
    const is_hidden = index === 2 && HIDDEN.includes(month);
    return {
      period,
      group: is_hidden
        ? null
        : {
            organizations: [9, 7, 5][index] ?? 0,
            rows: ([9, 7, 5][index] ?? 0) * 25 - month,
            all_rows: { mean: cents(typical * 1.03), deviation: cents(typical * 0.4) },
            by_organization: { mean: cents(typical), deviation: cents(typical * SPREAD) },
            most: { low: cents(typical * (1 - SPREAD)), high: cents(typical * (1 + SPREAD)) },
          },
      own:
        own?.has_data === true
          ? { rows: own.values?.rows ?? 0, average: own.values?.by_organization?.sum ?? 0 }
          : null,
    };
  }),
}));

export const resultPage: ResultPage = {
  parts: resultParts,
  total: resultParts.length,
  hidden: [partOf(ALONE)],
  ranges: [
    { field: FIELD.id, has_own: true, low: 166, high: 340 },
    { field: FIELD.id, has_own: false, low: 302, high: 725 },
  ],
};
