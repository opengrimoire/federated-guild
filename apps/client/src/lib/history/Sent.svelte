<script lang="ts">
  import type { StudyPage } from "$lib/backend/study";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    sent: StudyPage["sent"];
  }

  const { sent }: Props = $props();

  const t = $derived(words.t.history);
</script>

<ul>
  {#each sent as { sum, attempt, moment, count } (`${sum} ${attempt}`)}
    <li class="grid gap-x-8 border-b border-rule py-1.5 sm:grid-cols-[14rem_1fr_auto]">
      <span class="text-text-2">{words.format.recordMoment(moment)}</span>
      <span>{attempt === "first" ? t[sum] : t.again(t[sum])}</span>
      <span class="tabular-nums sm:text-right">{t.numbers(count, words.format.count(count))}</span>
    </li>
  {/each}
</ul>
