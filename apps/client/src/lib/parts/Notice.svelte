<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import type { Snippet } from "svelte";

  interface Props {
    /** What happened and what still works. */
    children: Snippet;
    /** What the user can do about it. */
    action?: Snippet;
  }

  const { children, action }: Props = $props();
</script>

<div role="status" class="flex flex-wrap items-center gap-x-4 gap-y-2">
  <p class="flex max-w-prose items-start gap-2">
    <TriangleAlert size="1rem" class="mt-0.5 shrink-0 text-problem" />
    <span>{@render children()}</span>
  </p>
  {@render action?.()}
</div>
