<script lang="ts">
  import { Action } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { StudyLine } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    app: Shell;
    line: StudyLine;
  }

  const { app, line }: Props = $props();

  type Act = "start" | "stop" | "withdraw";

  const t = $derived(words.t.study);
  const action = new Action();
  /** The action that waits for the second word of the person. */
  let asking = $state<Act>();

  const acts = $derived(
    (
      [
        ["start", line.can_start],
        ["stop", line.can_stop],
        ["withdraw", line.can_withdraw],
      ] as const
    ).flatMap(([act, can]) => (can ? [act] : [])),
  );
  const titles = $derived({ start: t.startTitle, stop: t.stopTitle, withdraw: t.withdrawTitle });
  const notes = $derived({
    start: [
      t.startNote(words.format.count(line.approvals ?? 0), words.format.count(line.invited)),
      ...(line.can_decide ? [t.startWithoutOwn] : []),
    ].join(" "),
    stop: t.stopNote,
    withdraw: t.withdrawNote,
  });

  async function act(chosen: Act): Promise<void> {
    if (await action.run(() => app.backend[chosen](line.id))) asking = undefined;
  }

  function close(): void {
    asking = undefined;
    action.problem = undefined;
  }
</script>

{#if acts.length > 0}
  <div class="mt-4 flex flex-wrap gap-2">
    {#each acts as act (act)}<Button onclick={() => (asking = act)}>{t[act]}</Button>{/each}
  </div>
{/if}

{#snippet confirmation(chosen: Act)}
  <Dialog title={titles[chosen]} onclose={close}>
    <p>{notes[chosen]}</p>
    <Problem fault={action.problem} />
    {#snippet actions()}
      <Button onclick={close}>{t.cancel}</Button>
      <Button kind="main" pending={action.isRunning} onclick={() => void act(chosen)}>{t[chosen]}</Button>
    {/snippet}
  </Dialog>
{/snippet}
{#if asking !== undefined}{@render confirmation(asking)}{/if}
