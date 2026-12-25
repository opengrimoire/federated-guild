import { expect, test } from "@playwright/test";
import { APPROVED, openRecord, openStudy, UNDECIDED } from "./screens";

test("a person connects a file, answers its questions and approves the exact numbers", async ({ page }) => {
  await page.goto("/");
  await openStudy(page, UNDECIDED);
  const approve = page.getByRole("button", { name: "Approve and take part" });
  await expect(approve).toHaveCount(0);
  await page.getByRole("button", { name: "Choose a file" }).click();
  await expect(page.getByText("ventas 2025.csv")).toBeVisible();

  // The button goes to the first question while one is open.
  const next = page.getByRole("button", { name: "Go on to the decision" });
  const open = page.locator("[data-open]");
  await expect(page.getByText("3 answers are missing")).toBeVisible();
  await next.click();
  await expect(open.first()).toBeFocused();

  await page.getByRole("button", { name: "No value" }).click();
  await page.getByRole("combobox", { name: /^Bebidas/u }).click();
  await page.getByRole("option", { name: "Leave out" }).click();
  await page.getByRole("button", { name: "That is right" }).click();
  await expect(open).toHaveCount(0);
  await next.click();

  await expect(page.getByRole("heading", { level: 1 })).toHaveText(UNDECIDED);
  await expect(page.getByText("ventas 2025.csv")).toBeVisible();
  await expect(page.getByRole("table").first()).toBeVisible();
  // The person comes back to what leaves and not to the start of the page.
  await expect(page.getByRole("heading", { name: "Leaves this computer" })).toBeInViewport();
  await expect(page.getByRole("heading", { level: 1 })).not.toBeInViewport();
  await approve.click();
  await expect(approve).toHaveCount(0);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(UNDECIDED);

  // One step back goes to the list and not to the file.
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Studies");
});

test("a person says no without a file", async ({ page }) => {
  await page.goto("/");
  await openStudy(page, UNDECIDED);
  const decline = page.getByRole("button", { name: "Do not take part" });
  await decline.click();
  await expect(decline).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Choose a file" })).toBeVisible();
});

test("the app asks once before an organization leaves a study", async ({ page }) => {
  await page.goto("/");
  await openStudy(page, APPROVED);
  const stop = page.getByRole("button", { name: "Stop taking part" });
  await stop.click();
  const dialog = page.getByRole("dialog", { name: "Stop taking part?" });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(stop).toBeFocused();
  await stop.click();
  await dialog.getByRole("button", { name: "Stop taking part" }).click();
  await expect(stop).toHaveCount(0);
});

test("a person reads a result with the keyboard and saves it", async ({ page }) => {
  await page.goto("/");
  await openStudy(page, /^Ventas mensuales de 2025/u);
  const chart = page.getByRole("slider", { name: /^Alimentos y bebidas/u });
  await expect(chart).toHaveAttribute("aria-valuetext", /^December 2025\. You: 2\d\d\.\d\d\. Average/u);
  await chart.focus();
  for (let steps = 0; steps < 3; steps += 1) await page.keyboard.press("ArrowLeft");
  await expect(chart).toHaveAttribute(
    "aria-valuetext",
    /^September 2025\. You have no number here\. .*9 organizations$/u,
  );
  const hidden = page.getByRole("slider", { name: /^Ropa/u });
  await hidden.focus();
  await page.keyboard.press("Home");
  await expect(hidden).toHaveAttribute(
    "aria-valuetext",
    "January 2025. You have no number here. Too few participants",
  );
  await page.getByText("1 part has too few participants").click();
  await expect(page.getByText("Joyería, Gasto por cliente")).toBeVisible();
  await page.getByRole("button", { name: "Save as CSV" }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
});

test("the pointer shows the numbers of one period beside each other", async ({ page }) => {
  await page.goto("/");
  await openStudy(page, /^Ventas mensuales de 2025/u);
  const chart = page.getByRole("slider", { name: /^Alimentos y bebidas/u });
  await chart.hover({ position: { x: 20, y: 60 } });
  for (const text of ["January 2025", "182.00", "214.00", "166.92 to 261.08"]) {
    await expect(chart.getByText(text)).toBeVisible();
  }
});

test("the record shows only the numbers that left, and opens from the study", async ({ page }) => {
  await page.goto("/");
  await openRecord(page);
  const food = page.getByRole("region", { name: /^Alimentos y bebidas/u });
  await expect(food.getByRole("row", { name: /^January 2025/u })).toContainText("182.00");
  await expect(food.getByRole("row", { name: /^March 2025/u })).toHaveText(
    /Only that you have enough data$/u,
  );
  await expect(food.getByRole("row", { name: /^September 2025/u })).toHaveText(/No data$/u);
  await page.getByRole("button", { name: "Save as CSV" }).click();
  await expect(page.getByText("Saved.")).toBeVisible();

  await page.getByRole("button", { name: "Look at the study" }).click();
  await page.getByRole("button", { name: "Look at the record" }).click();
  await expect(page.getByRole("heading", { name: "What left this computer" })).toBeVisible();
});
