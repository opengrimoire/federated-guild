<script lang="ts">
  import { Action, Answer } from "$lib/app/action.svelte";
  import Page from "$lib/app/Page.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { FileView } from "$lib/backend/file";
  import type { StudyPage } from "$lib/backend/study";
  import OwnFile from "$lib/file/OwnFile.svelte";
  import Button from "$lib/parts/Button.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import Result from "$lib/result/Result.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { reasonSentence, situationSentence, troubleSentence, waitSentences } from "$lib/texts/sentences";
  import Asked from "./Asked.svelte";
  import Management from "./Management.svelte";
  import Numbers from "./Numbers.svelte";
  import People from "./People.svelte";
  import Section from "./Section.svelte";
  import Seen from "./Seen.svelte";

  interface Props {
    app: Shell;
    /** Identifier of the study. */
    study: string;
    /** The person comes from the file, so the page opens at what leaves. */
    isFromFile: boolean;
  }

  const { app, study, isFromFile }: Props = $props();

  const t = $derived(words.t.study);
  const line = $derived(app.desk.studies.find(({ id }) => id === study));
  const reason = $derived(line && reasonSentence(line, words));
  const canDecide = $derived(line?.can_decide ?? false);
  const page = new Answer<StudyPage>();
  const file = new Answer<FileView | null>();
  const choosing = new Action();
  const action = new Action();
  /** The file, when it answers every question. */
  const ready = $derived(canDecide && file.value?.is_ready ? file.value : undefined);

  // The core sends the overview after each change of a study.
  $effect(() => {
    if (app.desk.overview) void page.ask(() => app.backend.study(study));
  });

  $effect(() => {
    if (canDecide) void file.ask(() => app.backend.file(study));
  });

  const connect = (): void => {
    app.open({ area: "studies", page: "file", study });
  };

  async function choose(): Promise<void> {
    await choosing.run(async () => {
      if (await app.backend.openFile(study)) connect();
    });
  }

  /** The page stays, but the buttons are gone and the state at the top is new. */
  const showState = (): void => {
    app.finish({ area: "studies", page: "study", study });
  };

  /** The buttons wait while another file opens, because the answer would be about the earlier one. */
  const isDecisionBusy = $derived(choosing.isRunning);
  let isPlaced = false;

  /** Shows what leaves, once, after the app put the page at its start. */
  function place(leaving: HTMLElement): void {
    if (!isFromFile || isPlaced) return;
    isPlaced = true;
    requestAnimationFrame(() => {
      leaving.scrollIntoView();
    });
  }

  async function approve(): Promise<void> {
    if (!ready) return;
    const { revision } = ready;
    if (await action.run(() => app.backend.approve(study, revision))) showState();
    else if (typeof action.problem === "object" && action.problem.code === "changed") {
      await file.ask(() => app.backend.file(study));
    }
  }

  async function decline(): Promise<void> {
    if (await action.run(() => app.backend.decline(study))) showState();
  }
</script>

{#snippet definition({ line, definition }: StudyPage)}
  <details class="mt-8">
    <summary class="w-fit cursor-pointer text-text-2">{t.definition}</summary>
    <p class="mt-3 max-w-prose text-text-2">{t.definitionNote}</p>
    <p class="mt-3 text-note text-text-2">{t.identifier}</p>
    <p class="break-all">{line.id}</p>
    <p class="mt-3 break-all whitespace-pre-wrap">{definition}</p>
  </details>
{/snippet}

{#snippet leaving(study: StudyPage, revision: number)}
  <div {@attach place}>
    <Section title={t.leaves} isBorder>
      <p class="max-w-prose">{t.most}</p>
      {#key revision}
        <Numbers
          study={study.content}
          none={t.noParts}
          load={(number: number) => app.backend.plannedNumbers(study.line.id, revision, number)}
        />
      {/key}
    </Section>
  </div>
{/snippet}

{#snippet decision(study: StudyPage)}
  <Section title={t.stays}>
    <OwnFile
      study={study.content}
      file={file.value ?? undefined}
      isChoosing={choosing.isRunning}
      onchoose={() => void choose()}
      onconnect={connect}
    />
    <div class="mt-3"><Problem fault={choosing.problem ?? file.problem} /></div>
  </Section>
  {#if ready}{@render leaving(study, ready.revision)}{/if}
{/snippet}

<Page {app} title={line?.title ?? words.t.areas.studies} isQuestion isStep>
  {#if line}
    {#if page.value?.content.purpose}
      <p class="mt-2 max-w-prose text-text-2">{page.value.content.purpose}</p>
    {/if}
    <p class="mt-3 font-semibold">{situationSentence(line, words, app.desk.now)}</p>
    {#if reason !== undefined}<p class="max-w-prose">{reason}</p>{/if}
    {#each waitSentences(line, words, app.desk.now) as sentence (sentence)}
      <p class="mt-1 max-w-prose">{sentence}</p>
    {/each}
    {#if line.fault}<p class="max-w-prose text-text-2">{troubleSentence(line.fault, words)}</p>{/if}
    <Management {app} {line} />
  {/if}
  {#if page.value}
    {#if line?.situation.state === "done"}
      <Section title={words.t.result.title}><Result {app} study={page.value.content} id={study} /></Section>
    {/if}
    <Section title={t.asked}><Asked study={page.value.content} /></Section>
    <Section title={t.people}><People study={page.value} /></Section>
    {#if canDecide}{@render decision(page.value)}{/if}
    {#if line?.sent != null}
      <Section title={words.t.history.leftTitle}>
        <p>{words.t.history.left(words.format.recordMoment(line.sent))}</p>
        <div class="mt-3">
          <Button
            onclick={() => {
              app.open({ area: "history", page: "record", study });
            }}
          >
            {words.t.history.look}
          </Button>
        </div>
      </Section>
    {/if}
    <Section title={t.sees}><Seen study={page.value} question="sees" /></Section>
    <Section title={t.exposed}><Seen study={page.value} question="exposed" /></Section>
    {@render definition(page.value)}
    {#if canDecide}
      <div class="mt-8 grid gap-3">
        <div class="flex flex-wrap gap-2">
          {#if ready}
            <Button
              kind="main"
              pending={action.isRunning}
              disabled={isDecisionBusy}
              onclick={() => void approve()}
            >
              {t.approve}
            </Button>
          {/if}
          {#if line?.situation.state === "proposed"}
            <Button pending={action.isRunning} disabled={isDecisionBusy} onclick={() => void decline()}>
              {t.decline}
            </Button>
          {/if}
        </div>
        <Problem fault={action.problem} />
      </div>
    {/if}
  {:else if page.problem !== undefined}
    <div class="mt-4"><Problem fault={page.problem} /></div>
  {:else}
    <div class="mt-6"><TableShape label={words.t.loading} rows={6} columns={1} /></div>
  {/if}
</Page>
