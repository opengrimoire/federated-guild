<script lang="ts">
  import type { StudyPage } from "$lib/backend/study";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    study: StudyPage;
    /** Which of the two questions of the page it answers. */
    question: "sees" | "exposed";
  }

  const { study, question }: Props = $props();

  const t = $derived(words.t.study);
  const seers = $derived([
    [t.seers.server, t.seers.serverSees],
    [t.seers.members, t.seers.membersSee],
    [t.seers.administrator, t.seers.administratorSees],
  ]);
</script>

{#if question === "sees"}
  <dl class="grid gap-x-8 sm:grid-cols-[10rem_1fr] sm:gap-y-3">
    {#each seers as [who, what] (who)}
      <dt class="text-text-2">{who}</dt>
      <dd class="max-w-prose max-sm:mb-3">{what}</dd>
    {/each}
  </dl>
{:else}
  <ul class="grid max-w-prose list-disc gap-2 pl-5">
    {#each study.exposures as exposure (exposure)}
      <li>{t.exposure[exposure](t.unitWords[study.content.row])}</li>
    {/each}
  </ul>
{/if}
