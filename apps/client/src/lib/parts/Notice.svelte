<script lang="ts">
  import Info from "@lucide/svelte/icons/info";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import type { Snippet } from "svelte";

  interface Props {
    /** What happened and what still works. */
    children: Snippet;
    /** What the user can do about it. */
    action?: Snippet;
    /** A note needs no act of the person. */
    kind?: "problem" | "note";
  }

  const { children, action, kind = "problem" }: Props = $props();
</script>

<div role="status" class="flex flex-wrap items-center gap-x-4 gap-y-2">
  <p class="flex max-w-prose items-start gap-2">
    {#if kind === "problem"}
      <TriangleAlert size="1rem" class="mt-0.5 shrink-0 text-problem" />
    {:else}
      <Info size="1rem" class="mt-0.5 shrink-0 text-text-2" />
    {/if}
    <span>{@render children()}</span>
  </p>
  {@render action?.()}
</div>
