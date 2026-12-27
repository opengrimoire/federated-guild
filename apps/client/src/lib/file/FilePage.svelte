<script lang="ts">
  import { onMount } from "svelte";
  import { Action, Answer } from "$lib/app/action.svelte";
  import Page from "$lib/app/Page.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { FileView } from "$lib/backend/file";
  import type { Study, StudyPage } from "$lib/backend/study";
  import Button from "$lib/parts/Button.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import Section from "$lib/study/Section.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Asked from "./Asked.svelte";
  import { Connection } from "./connection.svelte";
  import DateSource from "./DateSource.svelte";
  import FieldSource from "./FieldSource.svelte";
  import Findings from "./Findings.svelte";
  import { isOpen, type Place } from "./findings";
  import Reading from "./Reading.svelte";
  import RowChoices from "./RowChoices.svelte";
  import SegmentSource from "./SegmentSource.svelte";

  interface Props {
    app: Shell;
    /** Identifier of the study. */
    study: string;
  }

  const { app, study }: Props = $props();

  const t = $derived(words.t.file);
  const page = new Answer<StudyPage>();
  // Another study makes a new page.
  // svelte-ignore state_referenced_locally
  const connection = new Connection(app.backend, study);
  const choosing = new Action();
  let content = $state<HTMLElement>();

  const file = $derived(connection.file);
  const missing = $derived(file?.findings.filter(isOpen).length ?? 0);

  onMount(() => {
    void page.ask(() => app.backend.study(study));
    void connection.load();
  });

  async function choose(): Promise<void> {
    await choosing.run(async () => {
      const file = await app.backend.openFile(study);
      if (file) connection.open(file);
    });
  }

  /** Goes back to the decision, or to the first question without an answer. */
  function next(): void {
    if (connection.waiting > 0) return;
    if (file?.is_ready) {
      app.finish({ area: "studies", page: "study", study }, "leaving");
      return;
    }
    const first = content?.querySelector<HTMLElement>("[data-open]");
    first?.focus({ preventScroll: true });
    first?.scrollIntoView({ block: "center" });
  }
</script>

{#snippet findings(file: FileView, content: Study, place: Place)}
  <Findings {connection} {file} study={content} {place} />
{/snippet}

{#snippet editor(file: FileView, study: Study)}
  <div bind:this={content}>
    <Section title={t.connection}>
      <div class="@container -mt-3">
        <Asked label={t.date}>
          <DateSource {connection} {file} />
          {@render findings(file, study, "date")}
        </Asked>
        {#each study.fields as field (field.id)}
          <Asked label={field.label} notes={[field.meaning, field.unit].filter(Boolean)}>
            <FieldSource {connection} {file} {field} />
            {@render findings(file, study, `field:${field.id}`)}
          </Asked>
        {/each}
        {#each study.segments as segment (segment.id)}
          <Asked label={segment.label}>
            {@render findings(file, study, `segment:${segment.id}`)}
            <SegmentSource {connection} {file} {segment} />
          </Asked>
        {/each}
      </div>
    </Section>
    <Section title={t.rows}>
      {@render findings(file, study, "rows")}
      <RowChoices {connection} {file} />
    </Section>
    <Section title={t.reading}>
      {@render findings(file, study, "reading")}
      <div class="mt-4"><Reading {connection} {file} /></div>
    </Section>
  </div>
  <div class="mt-8 flex flex-wrap items-center gap-x-4 gap-y-2">
    <Button kind="main" pending={connection.waiting > 0} onclick={next}>{t.next}</Button>
    {#if missing > 0}<p role="status">{t.missing(missing, words.format.count(missing))}</p>{/if}
  </div>
{/snippet}

<Page {app} title={t.title} isStep>
  <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
    {#if file}<p class="min-w-0 wrap-anywhere">{file.name}</p>{/if}
    {#if file !== undefined}
      <Button kind={file ? "plain" : "main"} pending={choosing.isRunning} onclick={() => void choose()}>
        {file ? t.other : t.open}
      </Button>
    {/if}
  </div>
  <div class="mt-4 empty:hidden">
    <Problem fault={choosing.problem ?? connection.problem ?? page.problem} />
  </div>
  {#if file && page.value}
    {@render editor(file, page.value.content)}
  {:else if (file === undefined || !page.value) && connection.problem === undefined && page.problem === undefined}
    <div class="mt-6"><TableShape label={words.t.loading} rows={6} columns={1} /></div>
  {/if}
</Page>
