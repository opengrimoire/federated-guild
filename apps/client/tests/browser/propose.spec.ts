import { expect, test } from "@playwright/test";
import { openArea } from "./screens";

test("an administrator proposes a study from a template", async ({ page }) => {
  await page.goto("/");
  await openArea(page, /^Groups/u);
  await page.getByRole("button", { name: "Propose a study" }).click();
  await page.getByRole("button", { name: /^Average spend/u }).click();
  await expect(page.getByLabel("Question")).toHaveValue("How much does a customer spend?");
  const outcome = page.getByRole("complementary");
  await expect(outcome).toContainText("With 6 organizations, many parts of the result can stay hidden.");

  // The empty categories are a problem only after the first try, and get the focus.
  await expect(page.getByText("Write from 2 to 60 options.")).toHaveCount(0);
  await page.getByRole("button", { name: "Propose to the group" }).click();
  await expect(page.getByText("Write from 2 to 60 options.")).toBeVisible();
  await expect(page.getByLabel("Options")).toBeFocused();
  await page.keyboard.type("Food\nCrafts");
  await expect(page.getByText("Write from 2 to 60 options.")).toHaveCount(0);
  await expect(outcome).toContainText("24 parts");

  // Recent sales are refused beside the period.
  await page.getByRole("radio", { name: "Year" }).click();
  await expect(page.getByRole("combobox", { name: "Until" })).toHaveText("2024");

  // Leaving the page loses nothing.
  await openArea(page, /^Studies/u);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.getByLabel("Options")).toHaveValue("Food\nCrafts");

  await page.getByRole("button", { name: "Propose to the group" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Studies");
  await expect(page.getByText("How much does a customer spend?")).toBeVisible();
});

test("a study says beside each field what is wrong", async ({ page }) => {
  await page.goto("/");
  await openArea(page, /^Groups/u);
  await page.getByRole("button", { name: "Propose a study" }).click();
  await page.getByRole("button", { name: /^Another number/u }).click();
  await page.getByLabel("Organizations that it needs to start").fill("9");
  await expect(page.getByText("Write a number from 5 to 6.")).toBeVisible();
  await page.getByLabel("Highest accepted").fill("ten");
  await expect(page.getByText("Write a whole number.")).toBeVisible();
  await page.getByRole("button", { name: "Propose to the group" }).click();
  await expect(page.getByLabel("Question")).toBeFocused();
});
