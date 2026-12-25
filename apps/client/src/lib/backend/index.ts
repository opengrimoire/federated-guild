import type { Backend } from "./backend";

export type { Backend } from "./backend";
export { CoreError, faultOf } from "./errors";
export type * from "./types";
export { FAILURES, LANGUAGES, SIMPLE_FAULTS, STOPS, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "fixtures") return (await import("./fixtures")).fixtureBackend;
  return (await import("./tauri")).tauriBackend;
}
