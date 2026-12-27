<script lang="ts">
  import type { Study } from "$lib/backend/study";
  import { readPeriod } from "$lib/format/period";
  import { words } from "$lib/texts/index.svelte";
  import { periodName } from "$lib/texts/periods";
  import { limitsOf, withUnit } from "./fields";

  interface Props {
    study: Study;
  }

  const { study }: Props = $props();

  const t = $derived(words.t.study);
  const time = $derived(
    t.times[readPeriod(study.first_period).unit](
      periodName(study.first_period, words),
      periodName(study.last_period, words),
    ),
  );
  const enough = $derived(
    t.enough[study.row](
      words.format.count(study.rules.min_organizations),
      words.format.count(study.rules.min_rows),
    ),
  );
  /** Each number with the limits that it accepts, and what its rows are. */
  const fields = $derived(
    study.fields.map((field) => {
      const [low, high] = limitsOf(field, words);
      const rules = [
        t.accepted(low, withUnit(high, field.unit)),
        t.rows[study.row],
        ...(study.row === "record" ? [] : [t.combines[study.row][field.combine]]),
        field.commercial ? t.commercial : t.notCommercial,
      ];
      return { ...field, rules: rules.map((rule) => `${rule}.`).join(" ") };
    }),
  );
</script>

<dl class="grid gap-x-8 sm:grid-cols-[10rem_1fr] sm:gap-y-3">
  {#each fields as { id, label, meaning, rules } (id)}
    <dt class="wrap-break-word text-text-2">{label}</dt>
    <dd class="min-w-0 wrap-break-word max-sm:mb-3">
      {#if meaning}<p>{meaning}</p>{/if}
      <p class="text-note text-text-2">{rules}</p>
    </dd>
  {/each}
  {#each study.segments as { id, label, levels } (id)}
    <dt class="wrap-break-word text-text-2">{label}</dt>
    <dd class="min-w-0 wrap-break-word max-sm:mb-3">{levels.map((level) => level.label).join(", ")}</dd>
  {/each}
  <dt class="text-text-2">{t.time}</dt>
  <dd class="max-sm:mb-3">{time}</dd>
  <dt class="text-text-2">{t.hidden}</dt>
  <dd>{enough}</dd>
</dl>
