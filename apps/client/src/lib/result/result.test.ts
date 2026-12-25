import { describe, expect, it } from "vitest";
import { usual } from "$lib/backend/fixtures/groups";
import { resultPage, studyPage } from "$lib/backend/fixtures/study";
import type { ResultLine, ResultPart, Study } from "$lib/backend/study";
import { words } from "$lib/texts/index.svelte";
import { csvName, partView } from "./result";

const [line] = usual.studies;
const [own, , clothes] = resultPage.parts;
if (!line || !own || !clothes) throw new Error("the example is empty");
const study = studyPage(line).content;

const lineWith = (average: number | null, mean: number | null): ResultLine => ({
  period: "2025-01",
  group:
    mean === null
      ? null
      : {
          organizations: 6,
          rows: 60,
          all_rows: null,
          by_organization: { mean, deviation: 1 },
          most: { low: mean - 1, high: mean + 1 },
        },
  own: average === null ? null : { rows: 10, average },
});
const withLines = (...lines: ResultLine[]): ResultPart => ({ part: own.part, lines });
const withField = (change: object): Study => ({
  ...study,
  fields: study.fields.map((field) => ({ ...field, ...change })),
});

describe("the position of the organization", () => {
  it("compares only the periods where both have a number", () => {
    const part = withLines(lineWith(50, 100), lineWith(900, null), lineWith(null, 900), lineWith(70, 100));
    const { totals } = partView(part, study, words);
    expect(totals).toEqual({
      over: "For the 2 months with both numbers",
      own: "60.00 MXN",
      group: "100.00 MXN",
      difference: "-40.00 MXN",
      share: "40% less",
    });
  });

  it("has no total without a period in common", () => {
    expect(partView(withLines(lineWith(50, null)), study, words).totals).toBeUndefined();
    expect(partView(clothes, study, words).totals).toBeUndefined();
  });

  it("gives no share of a percentage, and none of a number that can be negative", () => {
    const part = withLines(lineWith(12, 10));
    const percent = partView(part, withField({ unit: "%" }), words).totals;
    expect(percent?.difference).toBe("+2.00 percentage points");
    expect(percent?.share).toBeUndefined();
    expect(partView(part, withField({ min: -5 }), words).totals?.share).toBeUndefined();
  });
});

describe("a period with too few participants", () => {
  const view = partView(clothes, study, words);

  it("has a name and never a count", () => {
    expect(view.hidden).toEqual(["January 2025", "February 2025"]);
    expect(view.lines[0]?.group).toBeUndefined();
    expect(view.columns[0]?.note).toBe("Too few participants");
    expect(view.organizations).toBe("5 organizations");
  });

  it("is a gap in the chart", () => {
    expect(view.columns.slice(0, 3).map(({ group }) => group === undefined)).toEqual([true, true, false]);
  });
});

it("a name of a file has no character that a system refuses", () => {
  expect(csvName('¿Ventas: 2025/2026? "prueba"', "Result")).toBe("¿Ventas 2025 2026 prueba.csv");
  expect(csvName("../..", "Result")).toBe("Result.csv");
  expect(csvName("x".repeat(300), "Result")).toHaveLength(84);
});
