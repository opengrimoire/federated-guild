<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { Action } from "./action.svelte";
  import Problem from "./Problem.svelte";

  interface Props {
    /** Asks for a place and writes the file. It returns `false` when the person chose no place. */
    save: () => Promise<boolean>;
  }

  const { save }: Props = $props();

  const t = $derived(words.t.save);
  const saving = new Action();
  let isSaved = $state(false);

  async function run(): Promise<void> {
    isSaved = false;
    await saving.run(async () => {
      isSaved = await save();
    });
  }
</script>

<div class="flex flex-wrap items-center justify-end gap-3">
  <p role="status" class="text-note text-text-2">{isSaved ? t.saved : ""}</p>
  <Button pending={saving.isRunning} onclick={() => void run()}>{t.table}</Button>
  <Problem fault={saving.problem} />
</div>
