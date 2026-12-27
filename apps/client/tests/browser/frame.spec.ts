import { expect, test } from "@playwright/test";
import { openArea } from "./screens";

const WIDE = { width: 1440, height: 900 };
const NARROW = { width: 640, height: 700 };

test.describe("the first start", () => {
  test.use({ locale: "es-MX", colorScheme: "dark" });

  test("follows the language and the theme of the system until the person chooses", async ({ page }) => {
    await page.goto("/");
    const root = page.locator("html");
    await expect(root).toHaveAttribute("lang", "es");
    await expect(root).toHaveAttribute("data-theme", "dark");
    await page.emulateMedia({ colorScheme: "light" });
    await expect(root).toHaveAttribute("data-theme", "light");
    await openArea(page, /^Configuración/u);
    await page.getByRole("radio", { name: "Oscuro" }).click();
    await page.getByRole("radio", { name: "English" }).click();
    await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
    await page.reload();
    await expect(root).toHaveAttribute("lang", "en");
    await expect(root).toHaveAttribute("data-theme", "dark");
  });
});

test("the areas open with the keyboard, and Alt and Left goes back", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await page.goto("/");
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText("Studies");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Studies 1 to decide" })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(heading).toHaveText("Groups");
  await expect(page.getByRole("button", { name: "Groups" })).toBeFocused();
  await expect(page.getByRole("button", { name: "Groups" })).toHaveAttribute("aria-current", "page");
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(heading).toHaveText("Studies");
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(heading).toHaveText("Studies");
});

test("each area starts at its top, and going back returns to the same place", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 400 });
  await page.goto("/");
  const main = page.getByRole("main");
  const scrolled = (): Promise<number> => main.evaluate((element) => element.scrollTop);
  await page.getByRole("heading", { name: "Ended" }).waitFor();
  await main.evaluate((element) => {
    element.scrollTop = 200;
  });
  await openArea(page, /^Groups/u);
  await expect.poll(scrolled).toBe(0);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect.poll(scrolled).toBe(200);
});

test("a narrow window has the areas behind one button", async ({ page }) => {
  await page.setViewportSize(NARROW);
  await page.goto("/");
  await expect(page.getByRole("navigation")).toHaveCount(0);
  await page.getByRole("button", { name: "Menu, 1 to decide" }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Settings");
  await expect(page.getByRole("navigation")).toHaveCount(0);
  await page.getByRole("button", { name: "Menu" }).click();
  await page.setViewportSize(WIDE);
  // The open menu has a navigation too, so only its button shows that the layout changed.
  await expect(page.getByRole("button", { name: "Menu" })).toHaveCount(0);
  await expect(page.getByRole("navigation")).toHaveCount(1);
  await page.setViewportSize(NARROW);
  await expect(page.getByRole("navigation")).toHaveCount(0);
});

test("a list that cannot open says why, and a second try opens it", async ({ page }) => {
  await page.goto("/?core=locked");
  await expect(page.getByRole("status")).toContainText("keyring");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("heading", { name: "Your decision" })).toBeVisible();
  await expect(page.getByRole("status")).toHaveCount(0);
  await expect(page.getByRole("main")).toBeFocused();
});

test("a server that does not answer does not hide what is already here", async ({ page }) => {
  await page.goto("/?core=offline");
  await expect(page.getByRole("status")).toContainText(
    "Comercios del centro histórico: The server does not answer. The app keeps trying.",
  );
  await expect(page.getByRole("status")).toContainText("Last answer:");
  await expect(page.getByText("Result with 21 organizations")).toBeVisible();
});

test("the app shows the license of each part", async ({ page }) => {
  await page.goto("/");
  await openArea(page, /^Settings/u);
  await page.getByRole("button", { name: "Licenses of its parts" }).click();
  const list = page.getByRole("dialog");
  await list.getByRole("button", { name: /^svelte 5/u }).click();
  await expect(list).toContainText("Permission is hereby granted, free of charge");
  await list.getByRole("button", { name: "Back" }).click();
  await expect(list.getByRole("button", { name: /^svelte 5/u })).toBeFocused();
  await list.getByRole("button", { name: /^rustls /u }).click();
  await expect(list).toContainText("Apache");
});
