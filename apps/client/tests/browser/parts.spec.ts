import findProblems from "./axe";
import { expect, type Page, test } from "@playwright/test";

const PARTS = "/src/dev/parts.html";

const last = (page: Page) => page.getByTestId("last");

test.beforeEach(async ({ page }) => {
  await page.goto(PARTS);
});

for (const theme of ["light", "dark"]) {
  test(`all parts are accessible in the ${theme} theme`, async ({ page }) => {
    await page.goto(`${PARTS}?${theme}`);
    await expect(page.getByRole("status", { name: "Preparing the study" })).toBeVisible();
    expect(await findProblems(page)).toEqual([]);
  });
}

test("a pending button keeps its width and the focus, and does nothing", async ({ page }) => {
  const button = page.getByRole("button", { name: "Join" });
  const before = await button.boundingBox();
  await button.click();
  await expect(last(page)).toHaveText("Last action: pending");
  await page.getByRole("button", { name: "Show all" }).click();
  await button.click({ force: true });
  await expect(last(page)).toHaveText("Last action: quiet");
  await expect(button).toBeFocused();
  expect((await button.boundingBox())?.width).toBe(before?.width);
});

test("a select works with the keyboard and the pointer", async ({ page }) => {
  const field = page.getByRole("combobox", { name: "Field" });
  await field.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("option", { name: "Sales" })).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("v");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(field).toHaveText("Visits");
  await expect(field).toBeFocused();
  await page.keyboard.press("Space");
  await page.keyboard.press("Home");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(field).toHaveText("Visits");
  await field.click();
  expect(await findProblems(page)).toEqual([]);
  await page.getByRole("option", { name: "Sales" }).click();
  await expect(field).toHaveText("Sales");
  await expect(field).toBeFocused();
  await field.click();
  await page.getByRole("heading", { name: "Parts" }).click();
  await expect(page.getByRole("listbox")).toHaveCount(0);
});

test("one choice of a group receives the focus, and the arrows change it", async ({ page }) => {
  await page.getByRole("radio", { name: "Months" }).first().focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("radio", { name: "Quarters" }).first()).toBeFocused();
  await expect(page.getByRole("radio", { name: "Quarters" }).first()).toBeChecked();
});

test("a menu runs one action and gives the focus back", async ({ page }) => {
  const button = page.getByRole("button", { name: "Export" }).last();
  await button.focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("menuitem", { name: "CSV" })).toBeFocused();
  expect(await findProblems(page)).toEqual([]);
  await page.keyboard.press("ArrowUp");
  const planned = page.getByRole("menuitem", { name: "Report" });
  await expect(planned).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(planned).toBeVisible();
  await page.keyboard.press("e");
  await page.keyboard.press("Enter");
  await expect(last(page)).toHaveText("Last action: excel");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(button).toBeFocused();
  await button.click();
  await expect(page.getByRole("menu")).toBeVisible();
  await button.click();
  await expect(page.getByRole("menu")).toHaveCount(0);
});

test("a popover closes with Escape, outside and with a second press", async ({ page }) => {
  const button = page.getByRole("button", { name: "Spread" });
  const popover = page.getByRole("dialog", { name: "Spread" });
  await button.click();
  await expect(popover).toBeFocused();
  const behind = await popover.evaluate((element) => getComputedStyle(element, "::backdrop").backgroundColor);
  expect(behind).toBe("rgba(0, 0, 0, 0)");
  await page.keyboard.press("Tab");
  await expect(popover.getByRole("button", { name: "Inside" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(popover).toHaveCount(0);
  await expect(button).toBeFocused();
  await button.click();
  await button.click();
  await expect(popover).toHaveCount(0);
  await button.click();
  await page.getByRole("textbox", { name: "Price" }).first().click();
  await expect(popover).toHaveCount(0);
  await expect(page.getByRole("textbox", { name: "Price" }).first()).toBeFocused();
});

test("a note appears for the keyboard at once and for the pointer after a moment", async ({ page }) => {
  const planned = page.getByRole("button", { name: "Reports" });
  await page.getByRole("button", { name: "Spread" }).focus();
  await page.keyboard.press("Tab");
  await expect(planned).toBeFocused();
  await expect(page.getByRole("tooltip")).toHaveText("Work in progress");
  await expect(planned).toHaveAccessibleDescription("Work in progress");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tooltip")).toHaveCount(0);
  await page.getByRole("button", { name: "Close" }).hover();
  await expect(page.getByRole("tooltip")).toHaveText("Close");
  await page.mouse.move(0, 0);
  await expect(page.getByRole("tooltip")).toHaveCount(0);
});

test("Escape closes the list in a dialog before the dialog", async ({ page }) => {
  const button = page.getByRole("button", { name: "Open the dialog" });
  await button.click();
  const dialog = page.getByRole("dialog", { name: "Export 12 months" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("combobox", { name: "Format" }).click();
  await expect(page.getByRole("listbox")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(dialog).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(button).toBeFocused();
});

test("a link asks the app to open its address", async ({ page }) => {
  await page.getByRole("link", { name: "Source of the project" }).click();
  await expect(last(page)).toHaveText("Last action: https://example.org/");
  expect(page.context().pages()).toHaveLength(1);
});

test("a surface stays inside a small window", async ({ page }) => {
  await page.setViewportSize({ width: 480, height: 400 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(480);
  await page.getByRole("combobox", { name: "Field" }).click();
  const box = await page.getByRole("listbox").boundingBox();
  expect(box?.x).toBeGreaterThanOrEqual(0);
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(480);
});
