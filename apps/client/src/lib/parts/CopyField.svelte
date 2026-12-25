<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import Button from "./Button.svelte";
  import { copyText } from "./clipboard";

  interface Props {
    label: string;
    /** Text that the person takes to another place. It cannot be changed here. */
    text: string;
  }

  const { label, text }: Props = $props();

  const t = $derived(words.t.copyField);
  let shown = $state<HTMLElement>();
  let result = $state<"copied" | "selected">();

  async function copy(): Promise<void> {
    if (!shown) return;
    result = (await copyText(text, shown)) ? "copied" : "selected";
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
    class="max-h-40 overflow-auto rounded-control border border-rule bg-surface p-2 break-all select-all"
  >
    {text}
  </div>
  <div class="flex items-center gap-3">
    <Button onclick={() => void copy()}>{t.copy}</Button>
    <span role="status" class="text-note text-text-2">{result === undefined ? "" : t[result]}</span>
  </div>
</div>
