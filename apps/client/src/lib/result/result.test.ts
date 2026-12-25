import { describe, expect, it } from "vitest";
import { usual } from "$lib/backend/fixtures/groups";
import { resultPage, studyPage } from "$lib/backend/fixtures/study";
import type { ResultLine, ResultPart, Study } from "$lib/backend/study";
import { words } from "$lib/texts/index.svelte";
import { partView } from "./result";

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
      side: "You are lower in all of them.",
      isFar: false,
    });
  });

  it("says in how many periods the difference has the same direction", () => {
    const totals = (...lines: ResultLine[]) => partView(withLines(...lines), study, words).totals;
    expect(totals(lineWith(50, 100), lineWith(60, 100), lineWith(110, 100))?.side).toBe(
      "You are lower in 2 of them.",
    );
    expect(totals(lineWith(50, 100))?.side).toBeUndefined();
    expect(totals(lineWith(100.001, 100), lineWith(100, 100))?.side).toBeUndefined();
  });

  it("subtracts the numbers that the person reads", () => {
    const { totals, lines } = partView(withLines(lineWith(10.004, 8.006)), study, words);
    expect(totals).toMatchObject({ own: "10.00 MXN", group: "8.01 MXN", difference: "+1.99 MXN" });
    expect(lines[0]?.group?.difference).toBe("+1.99");
  });

  it("asks to check the column when the numbers are very far from each other", () => {
    const isFar = (own: number, group: number, change = {}) =>
      partView(withLines(lineWith(own, group)), withField(change), words).totals?.isFar;
    expect([isFar(300, 100), isFar(299, 100), isFar(33, 100), isFar(34, 100)]).toEqual([
      true,
      false,
      true,
      false,
    ]);
    expect(isFar(90, 10, { unit: "%" })).toBe(false);
  });

  it("shows one decimal in the average of whole numbers", () => {
    const { totals } = partView(withLines(lineWith(12.34, 10)), withField({ decimals: 0 }), words);
    expect(totals).toMatchObject({ own: "12.3 MXN", group: "10.0 MXN", difference: "+2.3 MXN" });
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
