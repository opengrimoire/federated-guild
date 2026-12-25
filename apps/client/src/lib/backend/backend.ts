import type { About, Overview, Preferences, Setting } from "./types";

/** What the interface asks from the core. Each call can fail with a {@link CoreError}. */
export interface Backend {
  readonly preferences: () => Promise<Preferences>;
  readonly saveSetting: (setting: Setting) => Promise<void>;
  readonly about: () => Promise<About>;
  readonly showWindow: () => Promise<void>;
  /** Opens the data of the app and calls `onchange` now and after each change, or `onerror` when an answer cannot be read. */
  readonly followOverview: (
    onchange: (overview: Overview) => void,
    onerror: (error: unknown) => void,
  ) => Promise<void>;
  /** Asks the servers now, and not at the next regular time. */
  readonly look: () => Promise<void>;
}
