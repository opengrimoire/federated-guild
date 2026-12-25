<script lang="ts">
  import type { StudyPage } from "$lib/backend/study";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    study: StudyPage;
  }

  const { study }: Props = $props();

  const t = $derived(words.t.study);
  const known = $derived(study.participants ?? study.asked);
  /** The organizations that take part, or the ones that were asked when nobody knows yet. */
  const names = $derived(known && words.format.sorted(known));
  const count = $derived(names && words.format.count(names.length));
</script>

<dl class="grid gap-x-8 sm:grid-cols-[10rem_1fr] sm:gap-y-3">
  <dt class="text-text-2">{t.group}</dt>
  <dd class="min-w-0 wrap-break-word max-sm:mb-3">{study.group_name}</dd>
  <dt class="text-text-2">{t.server}</dt>
  <dd class="min-w-0 wrap-break-word max-sm:mb-3">{study.server}</dd>
</dl>
{#if names && count !== null}
  <p class="mt-3">{study.participants ? t.participants(count) : t.invited(count)}</p>
  <ul class="mt-1 columns-[14rem] gap-x-8">
    {#each names as name (name)}<li class="break-inside-avoid wrap-break-word text-text-2">{name}</li>{/each}
  </ul>
{:else}
  <p class="mt-3 text-text-2">{t.unknownPeople}</p>
{/if}
