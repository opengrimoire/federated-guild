import { expect, test } from "vitest";
import { en } from "./en";
import { es } from "./es";
import { systemLanguage } from "./index.svelte";

/** Lists the path and the value of each text. A function counts as a text with parts. */
function entries(value: unknown, path = ""): [string, unknown][] {
  if (typeof value !== "object" || value === null) return [[path, value]];
  return Object.entries(value).flatMap(([key, part]) => entries(part, path === "" ? key : `${path}.${key}`));
}

test("both languages have the same texts and none is empty", () => {
  expect(entries(es).map(([path]) => path)).toEqual(entries(en).map(([path]) => path));
  for (const [path, value] of [...entries(en), ...entries(es)]) expect(value, path).not.toBe("");
});

test("no text has a long dash, an ellipsis or a space at its ends", () => {
  for (const [path, value] of [...entries(en), ...entries(es)]) {
    if (typeof value === "string") expect(value, path).not.toMatch(/[\u2013\u2014\u2026]|--|\.\.\.|^\s|\s$/u);
  }
});

test("the first known language of the system wins", () => {
  expect(systemLanguage(["fr-FR", "es-AR", "en-US"])).toBe("es");
  expect(systemLanguage(["de"])).toBe("en");
});
