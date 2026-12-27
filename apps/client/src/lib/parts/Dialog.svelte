<script lang="ts">
  import type { Snippet } from "svelte";
  import { openLayer, returnFocus } from "./layers";

  interface Props {
    title: string;
    onclose: () => void;
    children: Snippet;
    /** Buttons, with the main one last. */
    actions: Snippet;
  }

  const { title, onclose, children, actions }: Props = $props();

  const id = $props.id();

  function show(element: HTMLDialogElement): () => void {
    const before = document.activeElement;
    element.showModal();
    const leave = openLayer({
      elements: [element],
      closesOutside: false,
      close: () => {
        onclose();
      },
    });
    return () => {
      leave();
      if (before instanceof HTMLElement) returnFocus(before);
    };
  }
</script>

<dialog
  {@attach show}
  aria-labelledby="{id}-title"
  class="m-auto rounded-float border border-rule bg-raised text-text shadow-[0_0_0_200vmax_var(--color-scrim)] max-h-[calc(100dvh-4rem)] w-[min(32rem,calc(100vw-2rem))] flex-col p-6 open:flex"
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <h2 id="{id}-title" class="text-section font-semibold">{title}</h2>
  <div class="mt-3 min-h-0 overflow-auto">{@render children()}</div>
  <div class="mt-6 flex flex-wrap justify-end gap-2">{@render actions()}</div>
</dialog>
