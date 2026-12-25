import { homedir } from "node:os";
import path from "node:path";
import { test } from "@playwright/test";
import { HEIGHT, LANGUAGES, openScreen, SCREENS, THEMES, WIDTHS } from "./screens";

const folder = process.env["GUILD_SHOTS_DIR"] ?? path.join(homedir(), ".cache/federated-guild/shots");

for (const locale of LANGUAGES) {
  for (const colorScheme of THEMES) {
    test.describe(`${locale} ${colorScheme}`, () => {
      test.use({ locale, colorScheme });
      for (const screen of SCREENS) {
        for (const width of WIDTHS) {
          test(`${screen.name} ${String(width)}`, async ({ page }) => {
            await page.setViewportSize({ width, height: HEIGHT });
            await openScreen(page, screen);
            const name = `${screen.name}-${String(width)}-${colorScheme}-${locale.slice(0, 2)}.png`;
            await page.screenshot({ path: path.join(folder, name), animations: "disabled" });
          });
        }
      }
    });
  }
}
