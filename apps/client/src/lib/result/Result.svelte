<script lang="ts">
  import { onMount } from "svelte";
  import { Action, Answer } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { ResultPage, ResultPart, Study } from "$lib/backend/study";
  import type { Most } from "$lib/chart/chart";
  import Mark from "$lib/chart/Mark.svelte";
  import Button from "$lib/parts/Button.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { csvName, partName } from "./result";
  import PartOfResult from "./PartOfResult.svelte";

  interface Props {
    app: Shell;
    study: Study;
    /** Identifier of the study. */
    id: string;
  }

  const { app, study, id }: Props = $props();

  const t = $derived(words.t.result);
  const pages = new Answer<readonly ResultPage[]>();
  const saving = new Action();
  let isSaved = $state(false);
  let isHiddenOpen = $state(false);

  const first = $derived(pages.value?.[0]);
  const parts = $derived((pages.value ?? []).flatMap((page) => page.parts));
  const hasOwn = (part: ResultPart): boolean => part.lines.some(({ own }) => own);
  /** The parts with numbers of the person come first. */
  const ownParts = $derived(parts.filter(hasOwn));
  const otherParts = $derived(parts.filter((part) => !hasOwn(part)));
  const hasBand = $derived(parts.some(({ lines }) => lines.some(({ group }) => group?.most)));
  const rangeOf = (part: ResultPart): Most =>
    first?.ranges.find(({ field, has_own }) => field === part.part.field && has_own === hasOwn(part)) ?? {
      low: 0,
      high: 1,
    };

  const more = (): Promise<void> =>
    pages.ask(async () => {
      const known = pages.value ?? [];
      return [...known, await app.backend.result(id, known.length)];
    });

  async function save(): Promise<void> {
    isSaved = false;
    await saving.run(async () => {
      isSaved = await app.backend.exportResult(id, csvName(study.title, t.fileName), t.file);
    });
  }

  onMount(() => void more());
</script>

{#snippet charts(shown: readonly ResultPart[])}
  <div class="mt-5 grid gap-6">
    {#each shown as part, index (index)}
      <PartOfResult {study} {part} range={rangeOf(part)} />
    {/each}
  </div>
{/snippet}

{#if first}
  <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
    {#if hasBand}
      <details class="min-w-0 flex-1 basis-64">
        <summary class="cursor-pointer text-text-2">
          <span class="inline-flex items-center gap-1.5"><Mark of="most" />{t.most}: {t.mostHelp}</span>
        </summary>
        <p class="mt-1 max-w-prose">{t.mostNote}</p>
      </details>
    {/if}
    <div class="flex items-center gap-3">
      <p role="status" class="text-note text-text-2">{isSaved ? t.saved : ""}</p>
      <Button pending={saving.isRunning} onclick={() => void save()}>{t.save}</Button>
    </div>
  </div>
  <Problem fault={saving.problem} />
  {#if ownParts.length > 0}
    {@render charts(ownParts)}
    {#if otherParts.length > 0}
      <h3 class="mt-8 border-b border-rule-strong pb-1 text-text-2">{t.others}</h3>
    {/if}
  {:else}
    <p class="mt-3 max-w-prose">{t.noOwn}</p>
  {/if}
  {@render charts(otherParts)}
  {#if parts.length < first.total}
    <div class="mt-4"><Button onclick={() => void more()}>{words.t.study.moreParts}</Button></div>
  {/if}
  {#if first.hidden.length > 0}
    <details class="mt-5" bind:open={isHiddenOpen}>
      <summary class="w-fit cursor-pointer text-text-2">
        {t.hiddenParts(first.hidden.length, words.format.count(first.hidden.length))}
      </summary>
      {#if isHiddenOpen}
        <ul class="mt-1 columns-[14rem] gap-x-8">
          {#each first.hidden as part, index (index)}
            <li class="break-inside-avoid wrap-break-word">{partName(part, study)}</li>
          {/each}
        </ul>
      {/if}
    </details>
  {/if}
{:else if pages.problem === undefined}
  <TableShape label={words.t.loading} columns={3} />
{/if}
{#if pages.problem !== undefined}<div class="mt-4"><Problem fault={pages.problem} /></div>{/if}
