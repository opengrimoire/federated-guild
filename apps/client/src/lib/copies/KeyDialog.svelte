<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import CopyField from "$lib/parts/CopyField.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    copyKey: string;
    onclose: () => void;
  }

  const { copyKey, onclose }: Props = $props();

  const t = $derived(words.t.copies);
  let isCopied = $state(false);
  let isWarned = $state(false);

  /** A person can write the key on paper, so a second press closes the dialog. */
  function close(): void {
    if (isCopied || isWarned) onclose();
    else isWarned = true;
  }
</script>

<!-- Escape does nothing here, because nobody can see this key again. -->
<Dialog title={t.keyTitle} onclose={() => undefined}>
  <CopyField label={t.keyTitle} text={copyKey} oncopied={() => (isCopied = true)} />
  <p class="mt-4">{t.keyNote}</p>
  {#if isWarned && !isCopied}<div class="mt-4"><Notice>{t.notCopied}</Notice></div>{/if}
  {#snippet actions()}
    <Button kind="main" onclick={close}>{t.keep}</Button>
  {/snippet}
</Dialog>
