import type { Backend } from "./backend";

export type { Backend } from "./backend";
export type * from "./draft";
export { TEMPLATES } from "./draft";
export { CoreError, faultOf } from "./errors";
export type * from "./file";
export { DELIMITERS, ENCODINGS } from "./file";
export type * from "./study";
export { COMBINES, EXPOSURES, ROWS } from "./study";
export type * from "./types";
export { FAILURES, LANGUAGES, SIMPLE_FAULTS, STOPS, THEMES } from "./types";

/** Loads the core of this build. The build tool removes the branch that it does not need. */
export async function loadBackend(): Promise<Backend> {
  if (import.meta.env.MODE === "fixtures") return (await import("./fixtures")).fixtureBackend;
  return (await import("./tauri")).tauriBackend;
}
