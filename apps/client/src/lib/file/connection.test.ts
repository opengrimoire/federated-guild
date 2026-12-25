import { describe, expect, it, vi } from "vitest";
import type { Backend } from "$lib/backend";
import type { Answer, FileView } from "$lib/backend/file";
import { openedFile } from "$lib/backend/fixtures/file";
import { Connection } from "./connection.svelte";

const file = openedFile("study");
/** The texts without an answer, in the only part of the example that a test needs. */
const textsIn = (view: FileView): readonly string[] =>
  view.mapping.filters.flatMap((it) => Object.keys(it.texts));
const withTexts = (texts: readonly string[], revision: number): FileView => ({
  ...file,
  revision,
  mapping: {
    ...file.mapping,
    filters: [
      { column: { name: "Status", number: 1 }, texts: Object.fromEntries(texts.map((it) => [it, "keep"])) },
    ],
  },
});
const nothing: Answer = { kind: "filters", filters: [] };

function connect(first: FileView, answers: readonly (() => Promise<FileView>)[]) {
  const left = [...answers];
  const answer = vi.fn(() => {
    const next = left.shift();
    if (!next) throw new Error("the page asked too often");
    return next();
  });
  const connection = new Connection({ answer } as Partial<Backend> as Backend, "study");
  connection.open(first);
  return { answer, connection };
}

describe("one answer for many texts", () => {
  it("goes on while the core sends more of them", async () => {
    const { answer, connection } = connect(withTexts(["a", "b"], 1), [
      () => Promise.resolve(withTexts(["c"], 2)),
      () => Promise.resolve(withTexts([], 3)),
    ]);
    const seen: (readonly string[])[] = [];
    await connection.chooseForTexts(textsIn, (_, texts) => {
      seen.push(texts);
      return nothing;
    });
    expect(seen).toEqual([["a", "b"], ["c"]]);
    expect(answer).toHaveBeenCalledTimes(2);
  });

  it("ends when an answer changes nothing", async () => {
    const { answer, connection } = connect(withTexts(["a"], 1), [() => Promise.resolve(withTexts(["a"], 2))]);
    await connection.chooseForTexts(textsIn, () => nothing);
    expect(answer).toHaveBeenCalledTimes(1);
  });

  it("ends after a problem", async () => {
    const { answer, connection } = connect(withTexts(["a"], 1), [
      () => Promise.reject(new Error("no answer")),
    ]);
    await connection.chooseForTexts(textsIn, () => nothing);
    expect(answer).toHaveBeenCalledTimes(1);
    expect(connection.problem).toBe("other");
  });
});
