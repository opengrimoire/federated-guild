import { expect, test } from "vitest";
import { ANSWERS } from "./answers";
import contract from "./contract.json" with { type: "json" };
import { CoreError, readError } from "./errors";
import type { Schema } from "./schema";
import { FAILURES, SIMPLE_FAULTS, STOPS } from "./types";

const schemas: Readonly<Record<string, Schema<unknown>>> = ANSWERS;
/** What the interface sends. The core reads these examples in its own test. */
const QUESTIONS = ["answer", "new_group", "template", "setting", "result_words", "numbers_words"];

test("the interface reads every example that the core wrote", () => {
  expect(Object.keys(contract).sort()).toEqual([...Object.keys(schemas), ...QUESTIONS].sort());
  for (const [name, examples] of Object.entries(contract)) {
    if (QUESTIONS.includes(name)) continue;
    for (const example of examples) expect(schemas[name]?.(example, name)).toEqual(example);
  }
});

test("the core and the interface know the same names", () => {
  const codes = new Set(contract.fault.map(({ code }) => code));
  expect(codes).toEqual(new Set([...SIMPLE_FAULTS, "changed_sources", "unsafe_group", "too_few", "file"]));
  const reasons = (state: string) =>
    contract.overview[0]?.studies.flatMap(({ situation }) =>
      situation.state === state && "reason" in situation ? [situation.reason] : [],
    );
  expect(reasons("stopped")).toEqual([...STOPS]);
  expect(reasons("failed")).toEqual([...FAILURES]);
});

test("a fault of the core becomes an error, and anything else stays as it is", () => {
  const error = readError({ code: "too_few", found: 3, required: 20 });
  expect(error).toBeInstanceOf(CoreError);
  expect(error).toMatchObject({ fault: { code: "too_few", found: 3, required: 20 } });
  expect(readError({ code: "of another version" })).not.toBeInstanceOf(CoreError);
  expect(readError("text")).toBe("text");
});
