<script lang="ts">
  import Page from "$lib/app/Page.svelte";
  import type { Shell } from "$lib/app/shell";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.history);
  /** The studies that got numbers of this computer, from the last one. */
  const records = $derived(
    app.desk.studies
      .flatMap((study) => (study.sent === null ? [] : [{ study, sent: study.sent }]))
      .sort((one, other) => other.sent - one.sent),
  );
</script>

<Page {app} title={words.t.areas.history}>
  {#if records.length > 0}
    <ul class="mt-6 border-t border-rule-strong">
      {#each records as { study, sent } (study.id)}
        <li class="border-b border-rule">
          <button
            type="button"
            class="grid min-h-control w-full gap-x-8 px-2 py-2.5 text-left -outline-offset-2 hover:bg-hover sm:grid-cols-2"
            onclick={() => {
              app.open({ area: "history", page: "record", study: study.id });
            }}
          >
            <span class="block min-w-0">
              <span class="block wrap-break-word">{study.title}</span>
              <span class="block wrap-break-word text-note text-text-2">{app.desk.groupOf(study)?.name}</span>
            </span>
            <span class="block max-sm:mt-1">{t.left(words.format.recordMoment(sent))}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="mt-6">{t.none}</p>
  {/if}
</Page>
