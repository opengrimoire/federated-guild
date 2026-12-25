import type { Backend } from "$lib/backend";
import type { Desk } from "./desk.svelte";
import type { View } from "./route.svelte";

/** What each page can use. */
export interface Shell {
  readonly backend: Backend;
  readonly desk: Desk;
  readonly open: (view: View) => void;
  /** Opens the view after a finished step, which cannot be opened again with "back". */
  readonly finish: (view: View) => void;
  readonly back: () => void;
  /** Shows the key of a new copy. It stays when the page behind it changes, because nobody can see the key again. */
  readonly showCopyKey: (key: string) => void;
}
