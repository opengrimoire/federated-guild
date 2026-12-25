<script lang="ts">
  import { Action, Answer } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { Invited } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import TextArea from "$lib/parts/TextArea.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence } from "$lib/texts/sentences";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  /** Milliseconds after the last letter. A paste is one change, so it only waits once. */
  const PAUSE = 250;

  const t = $derived(words.t.join);
  /** An answer with the text that it belongs to. */
  const invited = new Answer<{ readonly text: string; readonly content: Invited }>();
  const action = new Action();
  let text = $state("");

  $effect(() => {
    const written = text.trim();
    if (written === "") {
      invited.set(undefined);
      return;
    }
    const read = async (): Promise<{ text: string; content: Invited }> => ({
      text: written,
      content: await app.backend.readInvitation(written),
    });
    const timer = setTimeout(() => void invited.ask(read), PAUSE);
    return () => {
      clearTimeout(timer);
    };
  });

  /** The text can change after the answer, and then the answer belongs to another invitation. */
  const problem = $derived(invited.problem === undefined ? undefined : faultSentence(invited.problem, words));
  const answer = $derived(
    invited.problem === undefined && invited.value?.text === text.trim() ? invited.value : undefined,
  );
  const found = $derived(answer?.content);

  async function join(): Promise<void> {
    if (!answer) return;
    const { text: read } = answer;
    if (await action.run(() => app.backend.join(read))) app.finish({ area: "groups" });
  }
</script>

<div class="grid max-w-prose gap-4">
  <TextArea label={t.invitation} note={t.note} error={problem} bind:value={text} spellcheck="false" />
  {#if found}
    <dl class="grid gap-x-8 gap-y-1 sm:grid-cols-[9rem_1fr]">
      <dt class="text-text-2">{t.group}</dt>
      <dd class="font-semibold wrap-break-word max-sm:mb-2">{found.name}</dd>
      <dt class="text-text-2">{t.organization}</dt>
      <dd class="wrap-break-word max-sm:mb-2">{found.organization}</dd>
      <dt class="text-text-2">{words.t.groups.server}</dt>
      <dd class="break-all">{found.server}</dd>
    </dl>
    {#if found.membership === "outside"}
      <div class="justify-self-start">
        <Button kind="main" pending={action.isRunning} onclick={() => void join()}>{t.join}</Button>
      </div>
    {:else}
      <p>{t.already}</p>
    {/if}
  {/if}
  <Problem fault={action.problem} />
</div>
