<script lang="ts">
  import type { DraftCheck } from "$lib/backend";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type StudyForm, wholeNumber } from "./form.svelte";

  interface Props {
    form: StudyForm;
    check: DraftCheck | undefined;
  }

  const { form, check }: Props = $props();

  const t = $derived(words.t.propose.outcome);
  const format = $derived(words.format);
  /** Organizations that the study can count on. */
  const group = $derived(Math.min(check?.members ?? 0, wholeNumber(form.minGroup) || 0));
</script>

{#snippet list(title: string, lines: readonly string[])}
  <h2 class="font-semibold">{title}</h2>
  <ul class="mt-1 mb-5 list-disc space-y-1 pl-4 marker:text-text-3">
    {#each lines as line (line)}<li>{line}</li>{/each}
  </ul>
{/snippet}

{@render list(t.sends, [t.has, t.rows[form.row], t.average])}
{@render list(t.gets, [t.group, t.spread, t.organizations])}
{#if check}
  {#if check.parts > 0}
    <p class="mb-2 text-text-2">{t.each[form.periodUnit](check.parts, format.count(check.parts))}</p>
  {/if}
  <p class="text-text-2">{t.hidden(format.count(check.min_organizations))}</p>
  {#if check.is_small && group > 0}
    <div class="mt-4"><Notice kind="note">{t.small(format.count(group))}</Notice></div>
  {/if}
{/if}
