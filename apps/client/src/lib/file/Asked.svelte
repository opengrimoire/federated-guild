<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** What the study asks for. */
    label: string;
    notes?: readonly string[];
    children: Snippet;
  }

  const { label, notes = [], children }: Props = $props();
</script>

<div
  class="grid gap-x-8 gap-y-2 border-b border-rule py-4 @2xl:grid-cols-[12rem_1fr]"
  role="group"
  aria-label={label}
>
  <div class="min-w-0 wrap-break-word">
    <h3 class="font-semibold">{label}</h3>
    {#each notes as note, index (index)}<p class="text-note text-text-2">{note}</p>{/each}
  </div>
  <div class="grid min-w-0 gap-3">{@render children()}</div>
</div>
