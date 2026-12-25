<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence } from "$lib/texts/sentences";
  import type { Desk } from "./desk.svelte";

  interface Props {
    title: string;
    desk: Desk;
    /** The page, for the time when the data is open. */
    children: Snippet;
  }

  const { title, desk, children }: Props = $props();

  const t = $derived(words.t.desk);
  const fault = $derived(desk.overview?.fault);
  /** The servers that do not work now. The app tries again alone. */
  const troubles = $derived(
    desk.groups.flatMap(({ id, name, fault }) => (fault ? [{ id, name, fault }] : [])),
  );
</script>

<div class="max-w-4xl">
  <h1 class="text-title font-semibold">{title}</h1>
  {#if desk.problem !== undefined}
    <div class="mt-4">
      <Notice>
        {faultSentence(desk.problem, words)}
        {#snippet action()}
          <Button pending={desk.isOpening} onclick={() => void desk.open()}>{words.t.tryAgain}</Button>
        {/snippet}
      </Notice>
    </div>
  {:else if !desk.overview}
    <div class="mt-6"><TableShape label={t.loading} rows={4} columns={1} /></div>
  {:else}
    {#if fault}<div class="mt-4"><Notice>{faultSentence(fault, words)}</Notice></div>{/if}
    {#each troubles as { id, name, fault } (id)}
      <div class="mt-4"><Notice>{t.of(name, faultSentence(fault, words))}</Notice></div>
    {/each}
    {#if troubles.length > 0 && desk.overview.checked !== null}
      <p class="mt-1 pl-6 text-note text-text-2">{t.checked(words.format.moment(desk.overview.checked))}</p>
    {/if}
    {@render children()}
  {/if}
</div>
