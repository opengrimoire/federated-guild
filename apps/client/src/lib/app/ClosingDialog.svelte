<script lang="ts">
  import type { Backend } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
  }

  const { backend }: Props = $props();

  const t = $derived(words.t.closing);
  let isAsking = $state(false);

  // The core closes the window alone when nobody can answer here.
  // svelte-ignore state_referenced_locally
  void backend.followClosing(() => (isAsking = true));

  async function keep(): Promise<void> {
    isAsking = false;
    await backend.minimizeWindow();
  }
</script>

{#if isAsking}
  <Dialog title={t.title} onclose={() => (isAsking = false)}>
    <p>{t.why}</p>
    {#snippet actions()}
      <Button onclick={() => void backend.closeWindow()}>{t.close}</Button>
      <Button kind="main" onclick={() => void keep()}>{t.keep}</Button>
    {/snippet}
  </Dialog>
{/if}
