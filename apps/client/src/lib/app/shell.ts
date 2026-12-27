import type { Backend } from "$lib/backend";
import type { StudyForm } from "$lib/propose/form.svelte";
import type { Desk } from "./desk.svelte";
import type { View } from "./route.svelte";

/** What each page can use. */
export interface Shell {
  readonly backend: Backend;
  readonly desk: Desk;
  readonly open: (view: View) => void;
  /** Opens the view after a finished step, which cannot be opened again with "back". The page of a study can open at what leaves this computer. */
  readonly finish: (view: View, place?: "leaving") => void;
  readonly back: () => void;
  /** Shows the key of a new copy. It stays when the page behind it changes, because nobody can see the key again. */
  readonly showCopyKey: (key: string) => void;
  /** Studies that the person prepares, by group and template. They stay while the app is open, so leaving the page loses nothing. */
  readonly forms: Map<string, StudyForm>;
}
