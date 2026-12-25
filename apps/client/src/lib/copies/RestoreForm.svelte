<script lang="ts">
  import { Action } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import Button from "$lib/parts/Button.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.copies);
  const action = new Action();
  let name = $state<string>();
  let key = $state("");

  const choose = (): Promise<boolean> =>
    action.run(async () => {
      name = (await app.backend.chooseCopy()) ?? name;
    });

  const restore = (): Promise<boolean> =>
    action.run(async () => {
      try {
        await app.backend.restore(key.trim());
      } finally {
        // A copy can be in its place although a later step failed.
        await app.desk.open();
      }
    });
</script>

<form
  class="grid max-w-prose justify-items-start gap-3"
  onsubmit={(event) => {
    event.preventDefault();
    if (key.trim() !== "") void restore();
  }}
>
  <div class="flex flex-wrap items-center gap-3">
    <Button pending={action.isRunning && name === undefined} onclick={() => void choose()}>{t.use}</Button>
    {#if name !== undefined}<span class="break-all">{name}</span>{/if}
  </div>
  {#if name !== undefined}
    <div class="w-full"><TextField label={t.key} bind:value={key} /></div>
    <Button
      kind="main"
      disabled={key.trim() === ""}
      pending={action.isRunning}
      onclick={() => void restore()}
    >
      {t.restore}
    </Button>
  {/if}
  <Problem fault={action.problem} />
</form>
