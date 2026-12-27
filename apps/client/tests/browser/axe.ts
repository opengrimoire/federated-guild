import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import type { Page } from "@playwright/test";
import type { AxeResults, RunOptions } from "axe-core";

const source = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
/** The rules of WCAG 2.2, level AA. */
const RULES: RunOptions = {
  runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
  resultTypes: ["violations"],
};

/** Returns each accessibility problem of the page with the elements that have it. */
export default async function findProblems(page: Page): Promise<string[]> {
  // The policy of the page forbids added scripts, but not what the test evaluates.
  await page.evaluate(source);
  // A panel that still opens has not its final size, and a color that still changes has not its contrast.
  await page.evaluate(() => Promise.allSettled(document.getAnimations().map((one) => one.finished)));
  const results = await page.evaluate<AxeResults, RunOptions>((options) => {
    const { axe } = window as unknown as { axe: { run: (options: RunOptions) => Promise<AxeResults> } };
    return axe.run(options);
  }, RULES);
  return results.violations.flatMap(({ id, impact, nodes }) =>
    nodes.map((node) => `${id} (${impact ?? "unknown"}): ${node.html}`),
  );
}
