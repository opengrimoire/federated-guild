<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import CopyField from "$lib/parts/CopyField.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    copyKey: string;
    onclose: () => void;
  }

  const { copyKey, onclose }: Props = $props();

  const t = $derived(words.t.copies);
</script>

<!-- Escape does nothing here, because nobody can see this key again. -->
<Dialog title={t.keyTitle} onclose={() => undefined}>
  <CopyField label={t.keyTitle} text={copyKey} />
  <p class="mt-4">{t.keyNote}</p>
  {#snippet actions()}
    <Button kind="main" onclick={onclose}>{t.keep}</Button>
  {/snippet}
</Dialog>
