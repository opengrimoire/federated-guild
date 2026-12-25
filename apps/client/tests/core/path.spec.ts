import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { Core, type Role, type Scenario } from "./core";

/** An idle app looks at the server each 30 seconds, and 19 organizations need time on a computer that also does other work. */
const ARRIVAL = { timeout: 180_000 };
/** The computers of the group look every few seconds, and each one waits for all the others. */
const RESULT = { timeout: 300_000 };

async function withCore(
  page: Page,
  scenario: Scenario,
  role: Role,
  use: (core: Core) => Promise<void>,
): Promise<void> {
  const core = await Core.start(scenario, role);
  try {
    await core.attach(page);
    await page.goto("/");
    await use(core);
  } finally {
    await core.stop();
  }
}

/** Connects the file of the person, confirms what the app found, and approves. */
async function takePart(page: Page, core: Core): Promise<void> {
  core.path = core.file;
  await page.getByRole("button", { name: "Choose a file" }).click();
  const next = page.getByRole("button", { name: "Go on to the decision" });
  await expect(next).toBeVisible();
  const confirm = page.getByRole("button", { name: "That is right" });
  while ((await confirm.count()) > 0) await confirm.first().click();
  // Two requests of one day can take the same time.
  const equal = page.getByRole("button", { name: "Use them" });
  if ((await equal.count()) > 0) await equal.click();
  await next.click();
  await expect(page.getByRole("heading", { name: "Connect a file" })).toHaveCount(0);
  await expect(page.getByRole("table").first()).toBeVisible();
  await page.getByRole("button", { name: "Approve and take part" }).click();
}

test("a member joins, takes part, and reads the result and the record", async ({ page }) => {
  await withCore(page, "shops", "member", async (core) => {
    await page.getByLabel("Invitation").fill(core.invitation ?? "");
    await expect(page.getByText("Independent shops")).toBeVisible();
    await page.getByRole("button", { name: "Join" }).click();
    await expect(page.getByRole("heading", { name: "Independent shops" })).toBeVisible();
    await page.getByRole("button", { name: /^Studies/u }).click();
    await page.getByRole("button", { name: /^How large is the average ticket/u }).click(ARRIVAL);
    await takePart(page, core);
    await expect(page.getByRole("slider", { name: /^Food/u })).toBeVisible(RESULT);

    const table = join(dirname(core.file), "record.csv");
    core.path = table;
    await page.getByRole("button", { name: "Look at the record" }).click();
    await page.getByRole("button", { name: "Save as CSV" }).click();
    await expect(page.getByText("Saved.")).toBeVisible();
    expect(await readFile(table, "utf8")).toContain("Independent shops");
  });
});

test("an administrator asks a question and the group answers", async ({ page }) => {
  await withCore(page, "offices", "administrator", async (core) => {
    await page.getByRole("button", { name: "Groups" }).click();
    await expect(page.getByText("Municipality 20", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Propose a study" }).click();
    await page.getByRole("button", { name: /^Days until an answer/u }).click();
    // The files of the other organizations have these words.
    await page.getByLabel("Name").last().fill("Procedure");
    await page.getByLabel("Options").fill("Construction license\nBusiness permit\nProperty certificate");
    await page.getByRole("button", { name: "Propose to the group" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      "How long do people wait for an answer?",
    );
    await takePart(page, core);
    // The file of one organization does not fit, so the study would wait for it.
    await expect(page.getByText("19 of 20 organizations are ready")).toBeVisible(ARRIVAL);
    await page.getByRole("button", { name: "Start now" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Start now" }).click();
    await expect(page.getByRole("slider", { name: /^Business permit/u })).toBeVisible(RESULT);
  });
});
