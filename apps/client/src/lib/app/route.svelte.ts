import type { Template } from "$lib/backend";

/** What the page area shows. A view without a `page` is the first one of its area. */
export type View =
  | { readonly area: "studies" | "groups" | "history" | "settings" }
  | { readonly area: "studies"; readonly page: "study" | "file"; readonly study: string }
  | { readonly area: "history"; readonly page: "record"; readonly study: string }
  | { readonly area: "groups"; readonly page: "join" | "create" }
  | {
      readonly area: "groups";
      readonly page: "propose";
      readonly group: string;
      /** The person chooses one first. */
      readonly template?: Template;
    };

interface Place {
  readonly view: View;
  /** Pixels above the visible part. */
  readonly scroll: number;
}

const isSame = (one: View, other: View): boolean => JSON.stringify(one) === JSON.stringify(other);

const pageOf = (view: View): string | undefined => ("page" in view ? view.page : undefined);

/** The view on screen and the ones before it. The app has no addresses, so the browser cannot keep them. */
export class Route {
  view = $state.raw<View>({ area: "studies" });
  #past: readonly Place[] = [];

  /** Opens a view, and remembers how far down the last one was. It returns whether the view changed. */
  open(view: View, scroll = 0): boolean {
    if (isSame(view, this.view)) return false;
    this.#past = [...this.#past, { view: this.view, scroll }];
    this.view = view;
    return true;
  }

  /** Opens the view that follows a finished step. The step is over, so going back does not return to it. */
  finish(view: View): void {
    const step = pageOf(this.view);
    this.#past = this.#past.filter(
      (place) => !isSame(place.view, view) && (step === undefined || pageOf(place.view) !== step),
    );
    this.view = view;
  }

  /** Returns to the view before this one, or to the first one of the area. It says how far down that one was. */
  back(): number | undefined {
    const before = this.#past.at(-1);
    if (before) {
      this.#past = this.#past.slice(0, -1);
      this.view = before.view;
      return before.scroll;
    }
    if (!("page" in this.view)) return undefined;
    this.view = { area: this.view.area };
    return 0;
  }
}
