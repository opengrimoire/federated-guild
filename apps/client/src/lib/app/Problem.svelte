<script lang="ts">
  import type { Fault } from "$lib/backend";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence } from "$lib/texts/sentences";

  interface Props {
    /** Why something did not work. Nothing shows nothing. */
    fault: Fault | "other" | undefined;
  }

  const { fault }: Props = $props();
</script>

{#if fault !== undefined}
  <Notice>{faultSentence(fault, words)}</Notice>
{/if}
