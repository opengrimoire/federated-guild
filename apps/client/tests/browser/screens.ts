import type { Page } from "@playwright/test";

/** A state of the interface that is worth looking at. */
export interface Screen {
  readonly name: string;
  /** State of the example core, from `src/lib/backend/fixtures/index.ts`. */
  readonly core?: string;
  /** Shows the text at twice its size. */
  readonly isLarge?: boolean;
  /** Brings the page from the start screen to this state. */
  readonly open?: (page: Page) => Promise<void>;
}

/** Makes the text twice as large, as a person can do in the system. */
export async function enlargeText(page: Page): Promise<void> {
  await page.addInitScript(() => {
    // This event comes before the app starts.
    document.addEventListener("readystatechange", () => (document.documentElement.style.fontSize = "200%"));
  });
}

const MENU = /^Men[uú]/u;

/** Opens an area, also when the navigation is behind the menu button. */
export async function openArea(page: Page, name: RegExp): Promise<void> {
  const menu = page.getByRole("button", { name: MENU });
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("navigation").getByRole("button", { name }).click();
}

const GROUPS = /^(Groups|Grupos)/u;
const PROPOSE = /^(Propose|Proponer) /u;

/** Opens the form of a new study. */
async function propose(page: Page, template: RegExp): Promise<void> {
  await openArea(page, GROUPS);
  await page.getByRole("button", { name: PROPOSE }).click();
  await page.getByRole("button", { name: template }).click();
  await page.getByRole("complementary").waitFor();
}
const SETTINGS = /^(Settings|Configuración)/u;

export const SCREENS: readonly Screen[] = [
  { name: "studies" },
  { name: "studies-empty", core: "empty" },
  { name: "studies-loading", core: "loading", open: (page) => page.getByRole("status").first().waitFor() },
  { name: "studies-offline", core: "offline" },
  { name: "studies-locked", core: "locked" },
  { name: "studies-large", isLarge: true },
  { name: "studies-lost", core: "lost", open: (page) => page.getByRole("status").first().waitFor() },
  {
    name: "start-join",
    core: "empty",
    open: async (page: Page): Promise<void> => {
      await page.getByLabel(/^Invit/u).fill("guild1-6f0a");
      await page.getByText("Hotel Aurora").waitFor();
    },
  },
  {
    name: "create",
    core: "empty",
    open: (page) => page.getByRole("button", { name: /^(Create a group|Crear un grupo)/u }).click(),
  },
  {
    name: "invitation",
    open: async (page: Page): Promise<void> => {
      await openArea(page, GROUPS);
      await page
        .getByRole("button", { name: /Invita.* (for|para) /u })
        .first()
        .click();
    },
  },
  {
    name: "copy-key",
    open: async (page: Page): Promise<void> => {
      await openArea(page, SETTINGS);
      await page.getByRole("button", { name: /^(Make a copy|Hacer una copia)/u }).click();
    },
  },
  {
    name: "templates",
    open: async (page: Page): Promise<void> => {
      await openArea(page, GROUPS);
      await page.getByRole("button", { name: PROPOSE }).click();
    },
  },
  { name: "propose", open: (page) => propose(page, /^(Average spend|Gasto promedio)/u) },
  {
    name: "propose-end",
    open: async (page: Page): Promise<void> => {
      await propose(page, /^(Average spend|Gasto promedio)/u);
      await page.getByRole("button", { name: PROPOSE }).scrollIntoViewIfNeeded();
    },
  },
  {
    name: "propose-problems",
    open: async (page: Page): Promise<void> => {
      await propose(page, /^(Another number|Otro número)/u);
      await page.getByRole("button", { name: PROPOSE }).click();
      await page.locator("[aria-invalid=true]").first().waitFor();
    },
  },
  {
    name: "propose-large",
    isLarge: true,
    open: (page) => propose(page, /^(Average spend|Gasto promedio)/u),
  },
  { name: "groups", open: (page) => openArea(page, GROUPS) },
  { name: "groups-large", isLarge: true, open: (page) => openArea(page, GROUPS) },
  { name: "settings", open: (page) => openArea(page, SETTINGS) },
  { name: "settings-large", isLarge: true, open: (page) => openArea(page, SETTINGS) },
  {
    name: "menu",
    open: async (page: Page): Promise<void> => {
      const menu = page.getByRole("button", { name: MENU });
      if (await menu.isVisible()) await menu.click();
    },
  },
];

/** Opens the app in one of its states. */
export async function openScreen(page: Page, { core, isLarge, open }: Screen): Promise<void> {
  if (isLarge) await enlargeText(page);
  await page.goto(core === undefined ? "/" : `/?core=${core}`);
  await page.getByRole("heading", { level: 1 }).waitFor();
  await open?.(page);
}

export const WIDTHS = [1440, 800, 480] as const;
export const THEMES = ["light", "dark"] as const;
export const LANGUAGES = ["en-US", "es-MX"] as const;
export const HEIGHT = 900;
