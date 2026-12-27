<script lang="ts">
  import type { Shell } from "$lib/app/shell";
  import { words } from "$lib/texts/index.svelte";
  import MakeCopy from "./MakeCopy.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.copies);
  const copy = $derived(app.desk.overview?.copy);
  /** Why a copy is useful now. */
  const reason = $derived.by(() => {
    if (!copy || app.desk.groups.length === 0) return undefined;
    if (copy.made === null) return t.never;
    if (copy.studies_after === 0) return undefined;
    return t.old(copy.studies_after, words.format.count(copy.studies_after), words.format.day(copy.made));
  });
</script>

{#if reason !== undefined}
  <div class="mt-6 grid justify-items-start gap-2">
    <p class="max-w-prose">{reason}</p>
    <MakeCopy {app} />
  </div>
{/if}
