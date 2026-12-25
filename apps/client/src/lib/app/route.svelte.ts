/** What the page area shows. */
export type View = { readonly area: "studies" } | { readonly area: "groups" } | { readonly area: "settings" };

/** The view on screen and the ones before it. The app has no addresses, so the browser cannot keep them. */
export class Route {
  view = $state.raw<View>({ area: "studies" });
  #past: readonly View[] = [];

  open(view: View): void {
    if (JSON.stringify(view) === JSON.stringify(this.view)) return;
    this.#past = [...this.#past, this.view];
    this.view = view;
  }

  /** Returns to the view before this one, if there is one. */
  back(): void {
    const before = this.#past.at(-1);
    if (!before) return;
    this.#past = this.#past.slice(0, -1);
    this.view = before;
  }
}
