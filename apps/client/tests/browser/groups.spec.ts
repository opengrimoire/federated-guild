import { expect, test } from "@playwright/test";
import { openArea } from "./screens";

const INVITATION = "guild1-6f0a";
const COPY_KEY = "guildkey1-4f1c2a9be07d35886a1f0c3d7e92b45514c08fd6a37be2901c5d6f7a8b9c0d1e";

test("a person joins with one paste and one confirmation, and the app offers a copy at once", async ({
  page,
}) => {
  await page.goto("/?core=empty");
  const invitation = page.getByLabel("Invitation");
  await invitation.fill("Hello, here is the text");
  await expect(page.getByText("The invitation is not complete.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Join" })).toHaveCount(0);
  await invitation.fill(INVITATION);
  await expect(page.getByText("Hoteles de la costa")).toBeVisible();
  await expect(page.getByText("Hotel Aurora")).toBeVisible();
  await page.getByRole("button", { name: "Join" }).click();
  await expect(page.getByRole("heading", { name: "Hoteles de la costa" })).toBeVisible();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Groups");

  await page.getByRole("button", { name: "Make a copy" }).click();
  const dialog = page.getByRole("dialog", { name: "Key of the copy" });
  await expect(dialog).toContainText(COPY_KEY);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  // A person who did not copy the key gets one warning, and can have it on paper.
  const close = dialog.getByRole("button", { name: "I have the key" });
  await close.click();
  await expect(dialog).toContainText("You did not copy the key.");
  await close.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Make a copy" })).toHaveCount(0);
});

test("an administrator creates a group and invites an organization", async ({ page }) => {
  await page.goto("/?core=empty");
  await page.getByRole("button", { name: "Create a group" }).click();
  const create = page.getByRole("button", { name: "Create", exact: true });
  await expect(create).toBeDisabled();
  await page.getByLabel("Name of the group").fill("Tiendas del puerto");
  await page.getByLabel("Address of the server").fill("a server");
  await create.click();
  await expect(page.getByText("This is not the address of a server.")).toBeVisible();
  await page.getByLabel("Address of the server").fill("https://guild.example");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Tiendas del puerto" })).toBeVisible();

  await page.getByLabel("Name of the organization").fill("Papelería Luna");
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Invitation for Papelería Luna" });
  await expect(dialog.getByRole("group")).toContainText("guild1-");
  await expect(dialog).toContainText("Send this text only to Papelería Luna,");
  await dialog.getByRole("button", { name: "Done" }).click();
  await page.getByRole("button", { name: "Show Invitation for Papelería Luna" }).click();
  await expect(dialog).toBeVisible();
});

test("text that cannot reach the clipboard is selected instead", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: () => Promise.reject(new Error("no permission")) },
    });
    Object.defineProperty(document, "execCommand", { value: () => false });
  });
  await page.goto("/");
  await openArea(page, /^Settings/u);
  await page.getByRole("button", { name: "Make a copy" }).click();
  await page.getByRole("button", { name: "Copy", exact: true }).click();
  await expect(page.getByText("The app could not copy it.")).toBeVisible();
  expect(await page.evaluate(() => getSelection()?.toString().trim())).toBe(COPY_KEY);

  // The copy with the keyboard counts, so there is no warning.
  await page.keyboard.press("Control+C");
  await page.getByRole("button", { name: "I have the key" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("data without its key goes on from a copy", async ({ page }) => {
  await page.goto("/?core=lost");
  await expect(page.getByRole("status")).toContainText("its key is not in the keyring");
  await page.getByRole("button", { name: "Choose the file of the copy" }).click();
  const restore = page.getByRole("button", { name: "Go on from this copy" });
  await page.getByLabel("Key of the copy").fill("another key");
  await restore.click();
  await expect(page.getByText("This key does not open the copy.")).toBeVisible();
  await page.getByLabel("Key of the copy").fill(COPY_KEY);
  await restore.click();
  await expect(page.getByRole("heading", { name: "Your decision" })).toBeVisible();
});

test("closing the window asks when a study needs the computer", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("heading", { name: "Your decision" }).waitFor();
  await page.evaluate(() => dispatchEvent(new Event("fixture:closing")));
  const dialog = page.getByRole("dialog", { name: "A study needs this computer" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Keep it open in the background" }).click();
  await expect(dialog).toHaveCount(0);
});
