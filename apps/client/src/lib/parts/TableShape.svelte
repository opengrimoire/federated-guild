<script lang="ts">
  interface Props {
    /** What is being prepared, for screen readers. */
    label: string;
    rows?: number;
    columns?: number;
  }

  const { label, rows = 12, columns = 4 }: Props = $props();

  /** Widths of the first bars, so that they look like words. */
  const WIDTHS = ["w-40", "w-56", "w-32", "w-48", "w-36"];
</script>

<!-- A fast answer shows nothing. The shape appears only after a moment. -->
<div class="shape" role="status" aria-label={label}>
  {#each { length: rows }, row (row)}
    <div class="flex h-row items-center gap-8 border-b border-rule" aria-hidden="true">
      <span class="flex-1">
        <span class={["block h-1.5 max-w-full bg-rule", WIDTHS[row % WIDTHS.length]]}></span>
      </span>
      {#each { length: columns }, column (column)}
        <span class="h-1.5 w-14 bg-rule max-sm:nth-[n+4]:hidden"></span>
      {/each}
    </div>
  {/each}
</div>

<style>
  .shape {
    animation: appear 0s 200ms both;
  }

  @keyframes appear {
    from {
      visibility: hidden;
    }
  }
</style>
