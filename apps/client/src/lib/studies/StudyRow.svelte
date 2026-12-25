<script lang="ts">
  import type { StudyLine } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { reasonSentence, situationSentence, troubleSentence } from "$lib/texts/sentences";

  interface Props {
    study: StudyLine;
    /** Name of its group. */
    group: string | undefined;
    /** The time now, in seconds since 1970. */
    now: number;
  }

  const { study, group, now }: Props = $props();

  const reason = $derived(reasonSentence(study, words));
</script>

<li class="grid gap-x-8 border-b border-rule py-2.5 sm:grid-cols-2">
  <div class="min-w-0">
    <p class="wrap-break-word">{study.title}</p>
    <p class="wrap-break-word text-note text-text-2">{group}</p>
  </div>
  <div class="max-sm:mt-1">
    <p>{situationSentence(study, words, now)}</p>
    {#if reason !== undefined}<p class="text-note text-text-2">{reason}</p>{/if}
    {#if study.fault}<p class="text-note text-text-2">{troubleSentence(study.fault, words)}</p>{/if}
  </div>
</li>
