<script lang="ts">
  import { words } from "$lib/texts/index.svelte";
  import type { View } from "./route.svelte";

  interface Props {
    view: View;
    /** Studies that wait for a decision. */
    undecided: number;
    onopen: (view: View) => void;
  }

  const { view, undecided, onopen }: Props = $props();

  const AREAS = ["studies", "groups", "history", "settings"] as const;

  const t = $derived(words.t.areas);
  const count = $derived(words.format.count(undecided));
</script>

<nav aria-label={t.label} class="flex min-h-full flex-col py-3">
  {#each AREAS as area (area)}
    <button
      type="button"
      aria-current={view.area === area ? "page" : undefined}
      class={[
        "flex h-control w-full items-center justify-between gap-2 border-l-2 px-4 text-left -outline-offset-2",
        "hover:bg-hover last:mt-auto",
        view.area === area ? "border-accent font-semibold" : "border-transparent",
      ]}
      onclick={() => {
        onopen({ area });
      }}
    >
      {t[area]}
      {#if area === "studies" && undecided > 0}
        <span aria-hidden="true" class="tabular-nums">{count}</span>
        <span class="sr-only">{t.undecided(count)}</span>
      {/if}
    </button>
  {/each}
</nav>
