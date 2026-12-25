<script lang="ts">
  import { Answer } from "$lib/app/action.svelte";
  import Page from "$lib/app/Page.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import SaveTable from "$lib/app/SaveTable.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { StudyPage } from "$lib/backend/study";
  import { tableName } from "$lib/format/fileName";
  import Button from "$lib/parts/Button.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import Numbers from "$lib/study/Numbers.svelte";
  import People from "$lib/study/People.svelte";
  import Section from "$lib/study/Section.svelte";
  import Seen from "$lib/study/Seen.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Sent from "./Sent.svelte";

  interface Props {
    app: Shell;
    /** Identifier of the study. */
    study: string;
  }

  const { app, study }: Props = $props();

  const t = $derived(words.t.history);
  const line = $derived(app.desk.studies.find(({ id }) => id === study));
  const page = new Answer<StudyPage>();

  // More numbers can leave while the page is open.
  $effect(() => {
    if (app.desk.overview) void page.ask(() => app.backend.study(study));
  });

  const save = (): Promise<boolean> =>
    app.backend.exportNumbers(
      study,
      tableName(t.fileName(line?.title ?? ""), words.t.areas.history),
      words.t.study.columns,
    );
</script>

<Page {app} title={line?.title ?? words.t.areas.history} isQuestion isStep>
  {#if page.value}
    {const record = $derived(page.value)}
    <dl class="mt-3 grid gap-x-8 sm:grid-cols-[10rem_1fr] sm:gap-y-3">
      {#if record.content.purpose}
        <dt class="text-text-2">{t.purpose}</dt>
        <dd class="max-w-prose min-w-0 wrap-break-word max-sm:mb-3">{record.content.purpose}</dd>
      {/if}
      {#if record.approved !== null}
        <dt class="text-text-2">{t.approved}</dt>
        <dd class="max-sm:mb-3">{words.format.recordMoment(record.approved)}</dd>
      {/if}
      <dt class="text-text-2">{words.t.study.identifier}</dt>
      <dd class="min-w-0 break-all max-sm:mb-3">{study}</dd>
    </dl>
    <div class="mt-4">
      <Button
        onclick={() => {
          app.open({ area: "studies", page: "study", study });
        }}
      >
        {t.study}
      </Button>
    </div>
    <Section title={t.leftTitle} isBorder>
      {#if record.sent.length > 0}
        <Sent sent={record.sent} />
        <p class="mt-4 max-w-prose">{t.protected}</p>
        <div class="mt-4"><SaveTable {save} /></div>
        {#key record.sent.length}
          <Numbers
            study={record.content}
            none={t.noParts}
            load={(number: number) => app.backend.sentNumbers(study, number)}
          />
        {/key}
      {:else}
        <p>{t.none}</p>
      {/if}
    </Section>
    <Section title={words.t.study.sees}><Seen study={record} question="sees" /></Section>
    <Section title={words.t.study.exposed}><Seen study={record} question="exposed" /></Section>
    <Section title={words.t.study.people}><People study={record} /></Section>
  {:else if page.problem !== undefined}
    <div class="mt-4"><Problem fault={page.problem} /></div>
  {:else}
    <div class="mt-6"><TableShape label={words.t.loading} rows={6} columns={1} /></div>
  {/if}
</Page>
