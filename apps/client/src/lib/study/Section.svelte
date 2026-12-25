<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    /** The line above what leaves this computer. */
    isBorder?: boolean;
    children: Snippet;
  }

  const { title, isBorder = false, children }: Props = $props();
</script>

<section class={["mt-8", isBorder && "border-t-2 border-text pt-4"]}>
  <h2 class={["text-section font-semibold", !isBorder && "border-b border-rule-strong pb-1.5"]}>{title}</h2>
  <div class="mt-3">{@render children()}</div>
</section>
