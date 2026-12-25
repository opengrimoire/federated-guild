import { expect, test } from "@playwright/test";
import findProblems from "./axe";
import { HEIGHT, openScreen, SCREENS, WIDTHS } from "./screens";

// Each theme and each language gets every screen once, and the narrow width has the most problems.
const LOOKS = [
  { locale: "en-US", colorScheme: "dark", width: WIDTHS[0] },
  { locale: "es-MX", colorScheme: "light", width: WIDTHS[2] },
] as const;

for (const { locale, colorScheme, width } of LOOKS) {
  test.describe(`${locale} ${colorScheme} ${String(width)}`, () => {
    test.use({ locale, colorScheme, viewport: { width, height: HEIGHT } });
    for (const screen of SCREENS) {
      test(`${screen.name} is accessible and fits its width`, async ({ page }) => {
        const faults: string[] = [];
        page.on("pageerror", (error) => faults.push(error.message));
        page.on("console", (message) => {
          if (message.type() === "error") faults.push(message.text());
        });
        await openScreen(page, screen);
        expect(await findProblems(page)).toEqual([]);
        const hidden = await page.getByRole("main").evaluate((main) =>
          [main, ...main.querySelectorAll("*")]
            .filter((element) => element.clientWidth > 0 && element.scrollWidth > element.clientWidth + 1)
            .filter((element) => !element.closest(".sr-only, [class*=sr-only]"))
            // A wide table has its own scroll box, that the keyboard can reach.
            .filter((element) => !element.closest("[role=region][tabindex='0']"))
            .map((element) => element.outerHTML.slice(0, 200)),
        );
        expect(hidden).toEqual([]);
        expect(faults).toEqual([]);
      });
    }
  });
}
