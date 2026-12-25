<script lang="ts">
  import type { StudyLine } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { periodName } from "$lib/texts/periods";
  import { reasonSentence, situationSentence, troubleSentence } from "$lib/texts/sentences";

  interface Props {
    study: StudyLine;
    /** Name of its group. */
    group: string | undefined;
    /** The time now, in seconds since 1970. */
    now: number;
    onopen: () => void;
  }

  const { study, group, now, onopen }: Props = $props();

  const reason = $derived(reasonSentence(study, words));
  const time = $derived(
    study.first_period === study.last_period
      ? periodName(study.first_period, words)
      : words.t.result.range(periodName(study.first_period, words), periodName(study.last_period, words)),
  );
</script>

<li class="border-b border-rule">
  <button
    type="button"
    class="grid min-h-control w-full gap-x-8 px-2 py-2.5 text-left -outline-offset-2 hover:bg-hover sm:grid-cols-2"
    onclick={onopen}
  >
    <span class="block min-w-0">
      <span class="block wrap-break-word">{study.title}</span>
      <span class="block wrap-break-word text-note text-text-2">{time}</span>
      <span class="block wrap-break-word text-note text-text-2">{group}</span>
    </span>
    <span class="block max-sm:mt-1">
      <span class="block">{situationSentence(study, words, now)}</span>
      {#if reason !== undefined}<span class="block text-note text-text-2">{reason}</span>{/if}
      {#if study.fault}
        <span class="block text-note text-text-2">{troubleSentence(study.fault, words)}</span>
      {/if}
    </span>
  </button>
</li>
