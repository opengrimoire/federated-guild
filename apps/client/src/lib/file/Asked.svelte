<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** What the study asks for. */
    label: string;
    note?: string | undefined;
    children: Snippet;
  }

  const { label, note, children }: Props = $props();
</script>

<div
  class="grid gap-x-8 gap-y-2 border-b border-rule py-4 @2xl:grid-cols-[12rem_1fr]"
  role="group"
  aria-label={label}
>
  <div class="min-w-0 wrap-break-word">
    <h3 class="font-semibold">{label}</h3>
    {#if note}<p class="text-note text-text-2">{note}</p>{/if}
  </div>
  <div class="grid min-w-0 gap-3">{@render children()}</div>
</div>
