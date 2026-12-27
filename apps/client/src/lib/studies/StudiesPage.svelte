<script lang="ts">
  import Page from "$lib/app/Page.svelte";
  import type { Shell } from "$lib/app/shell";
  import CopyOffer from "$lib/copies/CopyOffer.svelte";
  import Start from "$lib/groups/Start.svelte";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { partOf, PARTS } from "./parts";
  import StudyRow from "./StudyRow.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const desk = $derived(app.desk);
  const t = $derived(words.t.studies);
  /** A group where the person can propose a study. */
  const own = $derived(desk.groups.find((group) => group.is_administrator && group.members.length > 0));
  const isWaiting = $derived(desk.groups.every(({ membership }) => membership === "waiting"));
  const parts = $derived(
    PARTS.map((part) => ({
      part,
      studies: desk.studies.filter(({ situation }) => partOf(situation) === part),
    })).filter(({ studies }) => studies.length > 0),
  );
</script>

<Page {app} title={words.t.areas.studies}>
  {#if desk.groups.length > 0}<CopyOffer {app} />{/if}
  {#each parts as { part, studies } (part)}
    <section class="mt-8 first-of-type:mt-6">
      <h2 class="border-b border-rule-strong pb-1.5 text-section font-semibold">{t[part]}</h2>
      <ul>
        {#each studies as study (study.id)}<StudyRow
            {study}
            group={desk.groupOf(study)?.name}
            now={desk.now}
            onopen={() => {
              app.open({ area: "studies", page: "study", study: study.id });
            }}
          />{/each}
      </ul>
    </section>
  {:else}
    {#if desk.groups.length === 0}
      <Start {app} />
    {:else if own}
      <p class="mt-6 max-w-prose">{t.noneProposed}</p>
      <div class="mt-3">
        <Button
          onclick={() => {
            app.open({ area: "groups", page: "propose", group: own.id });
          }}
        >
          {words.t.propose.title}
        </Button>
      </div>
    {:else}
      <p class="mt-6 max-w-prose">{isWaiting ? words.t.groups.waiting : t.none}</p>
    {/if}
  {/each}
</Page>
