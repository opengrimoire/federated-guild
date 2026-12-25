import { defineConfig } from "@playwright/test";

/** The interface of a release. The tests connect it to the real core. */
const BUILD = "node_modules/.cache/core-app";
/** Another port than the tests with example answers, so both can run at the same time. */
const PORT = 1442;

export default defineConfig({
  testDir: "tests/core",
  outputDir: "node_modules/.cache/playwright-core",
  forbidOnly: Boolean(process.env["CI"]),
  // Each test starts a server and 19 organizations.
  workers: 1,
  timeout: 300_000,
  reporter: "line",
  use: { baseURL: `http://localhost:${String(PORT)}`, browserName: "chromium", actionTimeout: 30_000 },
  webServer: {
    command: [
      `pnpm exec vite build --outDir ${BUILD} --emptyOutDir --logLevel warn`,
      `pnpm exec vite preview --outDir ${BUILD} --port ${String(PORT)} --strictPort`,
    ].join(" && "),
    port: PORT,
    reuseExistingServer: false,
  },
});
