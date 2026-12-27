<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import { type Snippet, tick } from "svelte";
  import RestoreForm from "$lib/copies/RestoreForm.svelte";
  import Button from "$lib/parts/Button.svelte";
  import { returnFocus } from "$lib/parts/layers";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence, isPassing, troubleSentence } from "$lib/texts/sentences";
  import type { Shell } from "./shell";

  interface Props {
    app: Shell;
    title: string;
    /** The title is the question of a study. */
    isQuestion?: boolean;
    /** The page is a step inside its area, so it shows the way back. */
    isStep?: boolean;
    /** Actions beside the title. */
    actions?: Snippet;
    /** The page, for the time when the data is open. */
    children: Snippet;
  }

  const { app, title, isQuestion = false, isStep = false, actions, children }: Props = $props();

  const desk = $derived(app.desk);
  const t = $derived(words.t.desk);
  const fault = $derived(desk.overview?.fault);
  /** The servers that do not work now. */
  const troubles = $derived(
    desk.groups.flatMap(({ id, name, fault, answered }) => (fault ? [{ id, name, fault, answered }] : [])),
  );
  /** A copy can take the place of data that nobody can open. */
  const canRestore = $derived(
    typeof desk.problem === "object" &&
      ["key_missing", "wrong_key", "damaged_data"].includes(desk.problem.code),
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
  {#if isStep}
    <div class="mb-1 -ml-2">
      <Button kind="quiet" onclick={app.back}>
        <ArrowLeft size="1rem" class="text-text-2" />{words.t.back}
      </Button>
    </div>
  {/if}
  <div class="flex flex-wrap items-start justify-between gap-x-6 gap-y-2">
    <h1
      class={[
        "min-w-0 font-semibold wrap-break-word",
        isQuestion ? "text-question text-balance" : "text-title",
      ]}
    >
      {title}
    </h1>
    {#if actions && desk.overview && desk.problem === undefined}
      <div class="flex flex-wrap gap-2">{@render actions()}</div>
    {/if}
  </div>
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
    {#if canRestore}<div class="mt-6"><RestoreForm {app} /></div>{/if}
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
