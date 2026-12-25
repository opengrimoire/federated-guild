<script lang="ts">
  import type { Desk } from "$lib/app/desk.svelte";
  import Page from "$lib/app/Page.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { partOf, PARTS } from "./parts";
  import StudyRow from "./StudyRow.svelte";

  interface Props {
    desk: Desk;
  }

  const { desk }: Props = $props();

  const t = $derived(words.t.studies);
  const parts = $derived(
    PARTS.map((part) => ({
      part,
      studies: desk.studies.filter(({ situation }) => partOf(situation) === part),
    })).filter(({ studies }) => studies.length > 0),
  );
</script>

<Page title={words.t.areas.studies} {desk}>
  {#each parts as { part, studies } (part)}
    <section class="mt-8 first-of-type:mt-6">
      <h2 class="border-b border-rule-strong pb-1.5 text-section font-semibold">{t[part]}</h2>
      <ul>
        {#each studies as study (study.id)}<StudyRow
            {study}
            group={desk.groupOf(study)?.name}
            now={desk.now}
          />{/each}
      </ul>
    </section>
  {:else}
    <p class="mt-6">{desk.groups.length === 0 ? words.t.groups.none : t.none}</p>
  {/each}
</Page>
