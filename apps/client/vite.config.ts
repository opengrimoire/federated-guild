import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { releasePolicy } from "./vite.fixtures.ts";
import { licenses } from "./vite.licenses.ts";

/** Must match `devUrl` in `src-tauri/tauri.conf.json`. */
const DEV_PORT = 1440;
/** The page with all controls, for development and tests. A release never has it. */
const PARTS = "src/dev/parts.html";

export default defineConfig(({ mode }) => ({
  plugins: [tailwindcss(), svelte(), releasePolicy, licenses()],
  clearScreen: false,
  resolve: { alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) } },
  server: { port: DEV_PORT, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: {
    // WebKitGTK 2.42 and WebView2 are the oldest targets.
    target: ["safari17", "chrome120"],
    assetsInlineLimit: 0,
    // The texts of all licenses are one file, which loads only when a person opens them.
    chunkSizeWarningLimit: 1200,
    rolldownOptions: { input: mode === "fixtures" ? ["index.html", PARTS] : ["index.html"] },
  },
}));
