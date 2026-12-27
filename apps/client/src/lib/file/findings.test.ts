import { describe, expect, it } from "vitest";
import type { Finding, FileView } from "$lib/backend/file";
import { openedFile } from "$lib/backend/fixtures/file";
import { usual } from "$lib/backend/fixtures/groups";
import { studyPage } from "$lib/backend/fixtures/study";
import { words } from "$lib/texts/index.svelte";
import { columnName, columnOptions } from "./columns";
import { canChooseMark, findingsAt, findingSentence, isOpen, ordersOf, placeOf } from "./findings";

const [line] = usual.studies;
if (!line) throw new Error("the example has no study");
const study = studyPage(line).content;
const file = openedFile(line.id);
const at = (text: string, line = 4): { line: number; text: string } => ({ line, text });

describe("findings of a file", () => {
  it("shows each one beside what the person can change", () => {
    const place = (finding: Finding): string => placeOf(finding, study, file);
    expect(place({ kind: "dashes", field: "spend", example: at("-") })).toBe("field:spend");
    expect(place({ kind: "no_source", target: "spend" })).toBe("field:spend");
    expect(place({ kind: "no_source", target: "kind" })).toBe("segment:kind");
    expect(place({ kind: "no_date" })).toBe("date");
    expect(place({ kind: "missing_column", column: { name: "Departamento", number: 1 } })).toBe(
      "segment:kind",
    );
    expect(place({ kind: "missing_column", column: { name: "Fecha", number: 1 } })).toBe("date");
  });

  it("loses no finding between the places of the page", () => {
    const places = ["reading", "date", "rows", "field:spend", "segment:kind"] as const;
    expect(places.flatMap((place) => findingsAt(place, study, file))).toHaveLength(file.findings.length);
  });

  it("puts the ones that wait for an answer first", () => {
    expect(findingsAt("rows", study, file).map(isOpen)).toEqual([true, false]);
    const answered: FileView = {
      ...file,
      findings: file.findings.map((view) => ({ ...view, is_confirmed: view.need === "confirm" })),
    };
    expect(findingsAt("rows", study, answered).map(({ finding }) => finding.kind)).toEqual([
      "empty_periods",
      "totals",
    ]);
  });

  it("asks for the mark only when the file does not prove it", () => {
    expect(canChooseMark(at("1.234"), at("5,678"))).toBe(true);
    expect(canChooseMark(at("12.50"), at("5,678"))).toBe(false);
    expect(canChooseMark(at("$1.234"), at("5,67"))).toBe(false);
  });

  it("offers the year first only for a short year", () => {
    expect(ordersOf(at("03/04/2025"))).toEqual(["day_first", "month_first"]);
    expect(ordersOf(at("03/04/05"))).toContain("year_first");
  });

  it("says the line and the text of the file", () => {
    const sentence = findingSentence(
      { kind: "dashes", field: "spend", example: at("-", 1206) },
      study,
      file,
      words,
    );
    expect(sentence).toContain("1,206");
  });
});

describe("columns of a file", () => {
  const names = [
    { name: "Total", number: 1 },
    { name: "Total", number: 2 },
    { name: null, number: 3 },
    { name: "Fecha", number: 1 },
  ];
  const wide: FileView = { ...file, columns: names.map((column) => ({ column, examples: [] })) };

  it("have different names on the page", () => {
    const shown = names.map((column) => columnName(column, wide, words));
    expect(new Set(shown).size).toBe(names.length);
    expect(shown.at(-1)).toBe("Fecha");
  });

  it("come with the best ones first and only once", () => {
    const options = columnOptions(wide, [{ name: "Fecha", number: 1 }], words);
    expect(options[0]?.label).toBe("Fecha");
    expect(options).toHaveLength(names.length);
  });
});
