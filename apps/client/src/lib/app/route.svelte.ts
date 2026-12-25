/** What the page area shows. */
export type View = { readonly area: "studies" } | { readonly area: "groups" } | { readonly area: "settings" };

interface Place {
  readonly view: View;
  /** Pixels above the visible part. */
  readonly scroll: number;
}

/** The view on screen and the ones before it. The app has no addresses, so the browser cannot keep them. */
export class Route {
  view = $state.raw<View>({ area: "studies" });
  #past: readonly Place[] = [];

  /** Opens a view, and remembers how far down the last one was. It returns whether the view changed. */
  open(view: View, scroll = 0): boolean {
    if (JSON.stringify(view) === JSON.stringify(this.view)) return false;
    this.#past = [...this.#past, { view: this.view, scroll }];
    this.view = view;
    return true;
  }

  /** Returns to the view before this one, if there is one, and says how far down it was. */
  back(): number | undefined {
    const before = this.#past.at(-1);
    if (!before) return undefined;
    this.#past = this.#past.slice(0, -1);
    this.view = before.view;
    return before.scroll;
  }
}
