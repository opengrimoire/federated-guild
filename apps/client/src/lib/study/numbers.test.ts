import { describe, expect, it } from "vitest";
import { usual } from "$lib/backend/fixtures/groups";
import { numbersPage, studyPage } from "$lib/backend/fixtures/study";
import { words } from "$lib/texts/index.svelte";
import { numbersTable } from "./numbers";

const [line] = usual.studies;
const [part] = numbersPage.parts;
if (!line || !part) throw new Error("the example is empty");
const study = studyPage(line).content;

describe("numbers that leave", () => {
  const table = numbersTable(part, study, words);

  it("have one cell for each column", () => {
    for (const { cells } of table.lines) if (cells) expect(cells).toHaveLength(table.columns.length);
  });

  it("show every number of each period with data", () => {
    const numbers = part.lines.flatMap((line) =>
      line.has_data && line.values
        ? [
            line.values.rows,
            ...[line.values.all_rows, line.values.by_organization].flatMap((pair) =>
              pair ? [pair.sum, pair.squares] : [],
            ),
          ]
        : [],
    );
    expect(table.lines.flatMap(({ cells }) => cells ?? [])).toHaveLength(numbers.length);
  });
});
