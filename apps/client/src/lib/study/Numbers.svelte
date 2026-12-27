<script lang="ts">
  import { onMount } from "svelte";
  import { Answer } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { NumbersPage, Study } from "$lib/backend/study";
  import Button from "$lib/parts/Button.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { numbersTable } from "./numbers";

  interface Props {
    study: Study;
    /** What leaves when no part has data. */
    none: string;
    /** Asks for a page of the numbers. The parts with data come first. */
    load: (page: number) => Promise<NumbersPage>;
  }

  const { study, none, load }: Props = $props();

  const t = $derived(words.t.study);
  const pages = new Answer<readonly NumbersPage[]>();
  const first = $derived(pages.value?.[0]);
  const parts = $derived((pages.value ?? []).flatMap((page) => page.parts).filter((part) => part.has_data));
  const tables = $derived(parts.map((part) => numbersTable(part, study, words)));
  const others = $derived(first ? first.total - first.with_data : 0);

  const more = (): Promise<void> =>
    pages.ask(async () => {
      const known = pages.value ?? [];
      return [...known, await load(known.length)];
    });

  onMount(() => void more());
</script>

{#each tables as { name, unit, columns, lines }, index (index)}
  <div class="mt-5">
    <h3 class="mb-1 flex flex-wrap items-baseline justify-between gap-x-4 font-semibold">
      <span class="min-w-0 wrap-break-word">{name}</span>
      <span class="text-note font-normal text-text-2">{unit}</span>
    </h3>
    <!-- A narrow window scrolls the table, so the keyboard needs to get here. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="overflow-x-auto" role="region" aria-label={name} tabindex="0">
      <table class="w-full text-right tabular-nums">
        <thead class="text-note text-text-2">
          <tr class="border-b border-rule-strong">
            <th scope="col" class="py-1 pr-4 text-left font-normal">{t.columns.period}</th>
            {#each columns as column (column)}
              <th scope="col" class="py-1 pl-4 font-normal">{column}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each lines as { period, cells, note } (period)}
            <tr class="border-b border-rule">
              <th scope="row" class="py-1 pr-4 text-left font-normal whitespace-nowrap">{period}</th>
              {#each cells ?? [] as cell, column (column)}
                <td class="py-1 pl-4 text-own">{cell}</td>
              {:else}
                <td colspan={columns.length} class="py-1 pl-4 text-text-2">{note}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{/each}
{#if tables.length > 0}<p class="mt-3 max-w-prose text-note text-text-2">{t.squaresNote}</p>{/if}
{#if first && parts.length < first.with_data}
  <div class="mt-4"><Button onclick={() => void more()}>{t.moreParts}</Button></div>
{/if}
{#if first?.with_data === 0}
  <p class="mt-4 max-w-prose">{none}</p>
{:else if others > 0}
  <p class="mt-4 max-w-prose text-text-2">{t.otherParts(others, words.format.count(others))}</p>
{/if}
{#if !first && pages.problem === undefined}<TableShape label={words.t.loading} columns={3} />{/if}
{#if pages.problem !== undefined}<div class="mt-4"><Problem fault={pages.problem} /></div>{/if}
