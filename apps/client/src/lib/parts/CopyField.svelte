<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "./Button.svelte";
  import { copyText } from "./clipboard";
  import Notice from "./Notice.svelte";

  interface Props {
    label: string;
    /** Text that the person takes to another place. It cannot be changed here. */
    text: string;
    /** The text is in the clipboard, by the button or by the keyboard. */
    oncopied?: () => void;
  }

  const { label, text, oncopied }: Props = $props();

  const t = $derived(words.t.copyField);
  let shown = $state<HTMLElement>();
  let result = $state<"copied" | "selected">();

  function copied(): void {
    result = "copied";
    oncopied?.();
  }

  async function copy(): Promise<void> {
    if (!shown) return;
    if (await copyText(text, shown)) copied();
    else result = "selected";
  }
</script>

<div class="grid gap-2">
  <!-- The text can be longer than its place, so the keyboard needs to get here. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    bind:this={shown}
    role="group"
    tabindex="0"
    aria-label={label}
    oncopy={copied}
    class="max-h-40 overflow-auto rounded-control border border-rule bg-surface p-2 break-all select-all"
  >
    {text}
  </div>
  <div class="flex items-center gap-3">
    <Button onclick={() => void copy()}>{t.copy}</Button>
    <span role="status" class="text-note text-text-2">{result === "copied" ? t.copied : ""}</span>
  </div>
  {#if result === "selected"}<Notice>{t.selected}</Notice>{/if}
</div>
