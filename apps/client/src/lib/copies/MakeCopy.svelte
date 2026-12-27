<script lang="ts">
  import { Action } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.copies);
  const action = new Action();

  const make = (): Promise<boolean> =>
    action.run(async () => {
      const key = await app.backend.makeCopy(t.fileName(words.format.sortableDay(app.desk.now)));
      if (key !== null) app.showCopyKey(key);
    });
</script>

<div class="grid justify-items-start gap-2">
  <Button pending={action.isRunning} onclick={() => void make()}>{t.make}</Button>
  <Problem fault={action.problem} />
</div>
