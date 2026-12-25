<script lang="ts">
  import type { Placement } from "@floating-ui/dom";
  import type { Snippet } from "svelte";
  import { float } from "./float";
  import { openLayer, returnFocus } from "./layers";

  interface Props {
    /** Element that opened the surface. It gets the focus back. */
    anchor: HTMLElement;
    onclose: () => void;
    children: Snippet;
    /** Name of the surface for a screen reader. */
    label: string;
    placement?: Placement;
    /** The surface takes the focus. A list that is controlled from its field does not. */
    takesFocus?: boolean;
  }

  const { anchor, onclose, children, label, placement = "bottom-start", takesFocus = true }: Props = $props();

  function show(element: HTMLElement): () => void {
    const stop = float(element, anchor, placement);
    const leave = openLayer({
      elements: [element, anchor],
      closesOutside: true,
      close: () => {
        onclose();
      },
    });
    if (takesFocus) element.focus({ preventScroll: true });
    return () => {
      leave();
      stop();
      returnFocus(anchor);
    };
  }
</script>

<div
  {@attach show}
  class="floating overflow-auto p-1 outline-none"
  role={takesFocus ? "dialog" : undefined}
  aria-label={takesFocus ? label : undefined}
  tabindex="-1"
>
  {@render children()}
</div>
