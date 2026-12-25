import {
  type Backend,
  faultOf,
  type Language,
  type Preferences as Stored,
  type Setting,
  type Theme,
} from "$lib/backend";
import { systemLanguage, words } from "$lib/texts/index.svelte";

/** The choices of the person. They have an effect at once, and the core keeps them. */
class Preferences {
  theme = $state<Theme>("system");
  /** What the app could not do with the file of the choices. */
  trouble = $state<"read" | "save">();
  #backend: Backend | undefined;
  #saved = Promise.resolve();

  /** Reads the choices and applies them. The first start follows the language and the theme of the system. */
  async load(backend: Backend): Promise<void> {
    this.#backend = backend;
    let stored: Stored | undefined;
    try {
      stored = await backend.preferences();
    } catch (error) {
      faultOf(error);
    }
    this.trouble = stored === undefined ? "read" : undefined;
    this.theme = stored?.theme ?? "system";
    words.language = stored?.language ?? systemLanguage();
    this.#show();
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      this.#show();
    });
  }

  async chooseTheme(theme: Theme): Promise<void> {
    this.theme = theme;
    this.#show();
    await this.#save({ name: "theme", value: theme });
  }

  async chooseLanguage(language: Language): Promise<void> {
    words.language = language;
    this.#show();
    await this.#save({ name: "language", value: language });
  }

  /** Puts the theme and the language on the page itself, where the styles and screen readers find them. */
  #show(): void {
    const isDark =
      this.theme === "system" ? matchMedia("(prefers-color-scheme: dark)").matches : this.theme === "dark";
    document.documentElement.dataset["theme"] = isDark ? "dark" : "light";
    document.documentElement.lang = words.language;
  }

  /** Saves one choice after another, so an older one never replaces a newer one. */
  #save(setting: Setting): Promise<void> {
    this.#saved = this.#saved.then(() => this.#store(setting));
    return this.#saved;
  }

  async #store(setting: Setting): Promise<void> {
    try {
      await this.#backend?.saveSetting(setting);
      this.trouble = undefined;
    } catch (error) {
      // The choice works until the app closes, and the settings say so.
      this.trouble = "save";
      faultOf(error);
    }
  }
}

export const preferences = new Preferences();
