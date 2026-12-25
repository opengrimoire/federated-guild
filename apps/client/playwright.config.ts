import { defineConfig } from "@playwright/test";

/** The interface with example answers. It is built apart, so it can never reach a release. */
const BUILD = "node_modules/.cache/fixtures-app";
/** Another port than development, so both can run at the same time. */
const PORT = 1441;

export default defineConfig({
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  forbidOnly: Boolean(process.env["CI"]),
  workers: 2,
  reporter: "line",
  use: { baseURL: `http://localhost:${String(PORT)}`, browserName: "chromium" },
  projects: [
    { name: "checks", testIgnore: "shots.spec.ts" },
    { name: "shots", testMatch: "shots.spec.ts" },
  ],
  webServer: {
    command: [
      `pnpm exec vite build --mode fixtures --outDir ${BUILD} --emptyOutDir --logLevel warn`,
      `pnpm exec vite preview --mode fixtures --outDir ${BUILD} --port ${String(PORT)} --strictPort`,
    ].join(" && "),
    port: PORT,
    reuseExistingServer: false,
  },
});
