/** A surface above the page, such as a menu, or a panel that Escape closes. */
export interface Layer {
  /** Elements that belong to the layer. A press on one of them does not close it. */
  readonly elements: readonly Element[];
  /** Tells whether a press outside closes the layer. */
  readonly closesOutside: boolean;
  readonly close: () => void;
}

/** Open layers, with the top one last. */
const layers: Layer[] = [];

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== "Escape" || event.defaultPrevented) return;
  event.preventDefault();
  layers.at(-1)?.close();
}

/** Closes the layers above the place of a press, from the top. */
function closeAbove(target: EventTarget | null): void {
  for (const layer of layers.toReversed()) {
    if (!layer.closesOutside) return;
    if (target instanceof Node && layer.elements.some((element) => element.contains(target))) return;
    layer.close();
  }
}

function onPointerdown(event: PointerEvent): void {
  closeAbove(event.target);
}

/** Puts a layer on top. The returned function removes it. */
export function openLayer(layer: Layer): () => void {
  if (layers.length === 0) {
    document.addEventListener("keydown", onKeydown);
    document.addEventListener("pointerdown", onPointerdown, { capture: true });
  }
  layers.push(layer);
  return () => {
    const index = layers.indexOf(layer);
    if (index >= 0) layers.splice(index, 1);
    if (layers.length > 0) return;
    document.removeEventListener("keydown", onKeydown);
    document.removeEventListener("pointerdown", onPointerdown, { capture: true });
  };
}

/** Gives the focus back when the element that had it is gone. */
export function returnFocus(to: HTMLElement): void {
  if (document.activeElement === null || document.activeElement === document.body) {
    to.focus({ preventScroll: true });
  }
}
