<script lang="ts">
  import type { ResultPart, Study } from "$lib/backend/study";
  import Chart from "$lib/chart/Chart.svelte";
  import type { Most } from "$lib/chart/chart";
  import Mark from "$lib/chart/Mark.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { partView } from "./result";

  interface Props {
    study: Study;
    part: ResultPart;
    /** The axis of all parts with the same number. */
    range: Most;
  }

  const { study, part, range }: Props = $props();

  const t = $derived(words.t.result);
  const view = $derived(partView(part, study, words));
  const heads = $derived([
    t.columns.own,
    t.columns.group,
    t.columns.difference,
    t.columns.low,
    t.columns.high,
    t.columns.organizations,
  ]);
</script>

{#snippet total(name: string, value: string, of?: "own" | "group", note?: string)}
  <div class="min-w-0">
    <dt class="flex items-center gap-1.5 text-note text-text-2">
      {#if of}<Mark {of} />{/if}{name}
    </dt>
    <dd class="wrap-anywhere">
      <span class="text-section font-semibold">{value}</span>
      {#if note !== undefined}<span class="text-text-2">{note}</span>{/if}
    </dd>
  </div>
{/snippet}

<article class="min-w-0 border-t border-rule pt-5 first:border-t-0 first:pt-0">
  <h3 class="flex flex-wrap items-baseline justify-between gap-x-4 font-semibold">
    <span class="min-w-0 wrap-break-word">{view.name}</span>
    {#if view.organizations !== undefined}
      <span class="text-note font-normal text-text-2">{view.organizations}</span>
    {/if}
  </h3>
  {#if view.totals}
    {const totals = $derived(view.totals)}
    <dl class="mt-2 flex flex-wrap gap-x-8 gap-y-2">
      {@render total(t.you, totals.own, "own")}
      {@render total(view.groupName, totals.group, "group")}
      {@render total(t.difference, totals.difference, undefined, totals.share)}
    </dl>
    <p class="mt-1 text-note text-text-2">
      {totals.over}. {totals.side}
    </p>
    {#if totals.isFar}<p class="mt-1 max-w-prose">{t.far}</p>{/if}
  {/if}
  <p class="mt-3 mb-1 text-note text-text-2" aria-hidden="true">{view.unit}</p>
  <Chart label={view.name} columns={view.columns} {range} groupName={view.groupName} show={view.show} />
  {#if view.hidden.length > 0}
    <p class="mt-1 text-note text-text-2">{t.tooFewIn(words.format.list(view.hidden))}</p>
  {/if}
  <details class="mt-2">
    <summary class="w-fit cursor-pointer text-text-2">{t.table}</summary>
    <!-- A narrow window scrolls the table, so the keyboard needs to get here. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="mt-1 overflow-x-auto" role="region" aria-label="{view.name}, {t.table}" tabindex="0">
      <table class="w-full text-right tabular-nums">
        <thead class="text-note text-text-2">
          <tr class="border-b border-rule-strong align-bottom">
            <th scope="col" class="py-1 pr-4 text-left font-normal">{t.columns.period}</th>
            {#each heads as head (head)}<th scope="col" class="py-1 pl-4 font-normal">{head}</th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each view.lines as { period, own, group } (period)}
            <tr class="border-b border-rule">
              <th scope="row" class="py-1 pr-4 text-left font-normal whitespace-nowrap">{period}</th>
              <td class={["py-1 pl-4", own === undefined ? "text-text-2" : "text-own"]}>
                {own ?? words.t.study.noData}
              </td>
              {#if group}
                <td class="py-1 pl-4">{group.average}</td>
                <td class="py-1 pl-4">{group.difference}</td>
                <td class="py-1 pl-4">{group.low}</td>
                <td class="py-1 pl-4">{group.high}</td>
                <td class="py-1 pl-4">{group.organizations}</td>
              {:else}
                <td colspan="5" class="py-1 pl-4 text-text-2">{t.tooFew}</td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </details>
</article>
