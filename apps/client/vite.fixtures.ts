import type { Plugin } from "vite";
import tauri from "./src-tauri/tauri.conf.json" with { type: "json" };

/** The policy of the window in a release. Only the core has another address here. */
const policy = Object.entries({ ...tauri.app.security.csp, "connect-src": "'self'" })
  .map(([name, sources]) => `${name} ${sources}`)
  .join("; ");

/** Gives the interface with example answers the same policy as a release, so a test finds what it forbids. */
export const releasePolicy: Plugin = {
  name: "release-policy",
  configurePreviewServer: ({ middlewares }) => {
    middlewares.use((_, response, next) => {
      response.setHeader("Content-Security-Policy", policy);
      next();
    });
  },
};
