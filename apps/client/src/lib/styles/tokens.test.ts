import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string => readFileSync(new URL(path, import.meta.url), "utf8");
const tokens = read("tokens.css");
const [lightPart, darkPart] = tokens.split(':root[data-theme="dark"]');

function colors(source: string | undefined): Map<string, string> {
  const found = (source ?? "").matchAll(/--color-([\w-]+):\s*(#[0-9a-f]{6});/gu);
  return new Map([...found].map(([, name, value]) => [name ?? "", value ?? ""]));
}

/** Contrast of two colors, as WCAG 2.2 defines it. */
function contrast(first: string, second: string): number {
  const light = (color: string): number => {
    const parts = [1, 3, 5].map((start) => {
      const part = parseInt(color.slice(start, start + 2), 16) / 255;
      return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * (parts[0] ?? 0) + 0.7152 * (parts[1] ?? 0) + 0.0722 * (parts[2] ?? 0);
  };
  const [low, high] = [light(first), light(second)].sort((a, b) => a - b);
  return ((high ?? 0) + 0.05) / ((low ?? 0) + 0.05);
}

const BACKGROUNDS = ["frame", "surface", "raised", "hover"];
const TEXTS = ["text", "text-2", "text-3", "accent", "own", "problem"];
/** Pairs of a color and its background, with the lowest contrast that is allowed. */
const PAIRS: readonly (readonly [string, string, number])[] = [
  ...TEXTS.flatMap((text) => BACKGROUNDS.map((background) => [text, background, 4.5] as const)),
  ...BACKGROUNDS.map((background) => ["rule-strong", background, 3] as const),
  ["group", "surface", 3],
  ["group", "group-soft", 3],
  ["text", "group-soft", 4.5],
  ["own", "own-soft", 4.5],
  ["own", "group-soft", 3],
  ["text", "own-soft", 4.5],
  ["text-2", "own-soft", 4.5],
  ["on-accent", "accent", 4.5],
];

const themes = { light: colors(lightPart), dark: colors(darkPart) };

test.each(Object.entries(themes))("each pair of colors has enough contrast in the %s theme", (_, theme) => {
  const weak = PAIRS.map(([color, background, least]) => {
    const found = contrast(theme.get(color) ?? "", theme.get(background) ?? "");
    return { color, background, least, found };
  }).filter(({ least, found }) => !(found >= least));
  expect(weak).toEqual([]);
});

test("both themes define the same colors", () => {
  expect([...themes.dark.keys()]).toEqual([...themes.light.keys()]);
});
