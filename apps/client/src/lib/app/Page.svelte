<script lang="ts">
  import { type Snippet, tick } from "svelte";
  import Button from "$lib/parts/Button.svelte";
  import { returnFocus } from "$lib/parts/layers";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence, isPassing, troubleSentence } from "$lib/texts/sentences";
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
  /** The servers that do not work now. */
  const troubles = $derived(
    desk.groups.flatMap(({ id, name, fault, answered }) => (fault ? [{ id, name, fault, answered }] : [])),
  );

  /** Milliseconds until a person asks what the app waits for. */
  const PATIENCE = 4000;

  let isSlow = $state(false);

  $effect(() => {
    if (!desk.isOpening) return;
    const timer = setTimeout(() => (isSlow = true), PATIENCE);
    return () => {
      clearTimeout(timer);
      isSlow = false;
    };
  });

  async function retry(event: MouseEvent): Promise<void> {
    const main = (event.currentTarget as HTMLElement).closest("main");
    await desk.open();
    await tick();
    // The button is gone when it worked.
    if (main) returnFocus(main);
  }
</script>

<div class="max-w-4xl">
  <h1 class="text-title font-semibold">{title}</h1>
  {#if desk.problem !== undefined}
    <div class="mt-4">
      <Notice>
        {faultSentence(desk.problem, words)}
        {#snippet action()}
          <Button pending={desk.isOpening} onclick={(event: MouseEvent) => void retry(event)}>
            {words.t.tryAgain}
          </Button>
        {/snippet}
      </Notice>
    </div>
  {:else if !desk.overview}
    <div class="mt-6"><TableShape label={t.loading} rows={4} columns={1} /></div>
    {#if isSlow}<div class="mt-4"><Notice kind="note">{t.slow}</Notice></div>{/if}
  {:else}
    {#if fault}<div class="mt-4"><Notice>{faultSentence(fault, words)}</Notice></div>{/if}
    {#each troubles as { id, name, fault, answered } (id)}
      <div class="mt-4">
        <Notice kind={isPassing(fault) ? "note" : "problem"}>
          {t.of(name, troubleSentence(fault, words))}
          {#if answered !== null}
            <span class="block text-note text-text-2">{t.answered(words.format.moment(answered))}</span>
          {/if}
        </Notice>
      </div>
    {/each}
    {@render children()}
  {/if}
</div>
