<script lang="ts">
  import { SHAPES } from "./chart";

  interface Props {
    of: "own" | "group" | "most";
  }

  const { of }: Props = $props();
</script>

<!-- The color and the shape of a series, beside its name. -->
<svg width="12" height="12" viewBox="-6 -6 12 12" aria-hidden="true" class="shrink-0">
  {#if of === "most"}
    <rect x="-6" y="-5" width="12" height="10" class="fill-group-soft" />
  {:else}
    <path d={SHAPES[of]} class={of === "own" ? "fill-own" : "fill-group"} />
  {/if}
</svg>
