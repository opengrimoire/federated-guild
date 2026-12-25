<script lang="ts">
  import { COMBINES, type RowUnit } from "$lib/backend";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TextArea from "$lib/parts/TextArea.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { FormErrors } from "./errors";
  import type { MeasureForm } from "./form.svelte";

  interface Props {
    measure: MeasureForm;
    row: RowUnit;
    errors: FormErrors["measures"][number] | undefined;
  }

  const { measure, row, errors }: Props = $props();

  /** Most decimals that the core accepts. */
  const MOST_DECIMALS = 6;

  const t = $derived(words.t.propose);
  const decimals = Array.from({ length: MOST_DECIMALS + 1 }, (_, count) => ({
    value: String(count),
    label: String(count),
  }));
  const ANSWERS = ["yes", "no"] as const;
</script>

<TextField label={t.label} error={errors?.label} bind:value={measure.label} />
<TextArea label={t.meaning} note={t.meaningNote} error={errors?.meaning} bind:value={measure.meaning} />
<div class="grid items-start @sm:grid-cols-2 gap-x-4 gap-y-5">
  <TextField label={t.unit} error={errors?.unit} bind:value={measure.unit} />
  <Select
    label={t.decimals}
    options={decimals}
    value={String(measure.decimals)}
    onselect={(count) => (measure.decimals = Number(count))}
  />
  <TextField label={t.min} error={errors?.min} inputmode="numeric" bind:value={measure.min} />
  <TextField label={t.max} error={errors?.max} inputmode="numeric" bind:value={measure.max} />
  <p class="col-span-full -mt-3 text-note text-text-3">{t.boundsNote}</p>
</div>
{#if row !== "record"}
  <div class="grid gap-1">
    <span class="text-text-2" aria-hidden="true">{t.combine[row]}</span>
    <Segmented
      label={t.combine[row]}
      options={COMBINES.map((value) => ({ value, label: t.combines[value] }))}
      value={measure.combine}
      onselect={(combine) => (measure.combine = combine)}
    />
  </div>
{/if}
<div class="grid gap-1">
  <span class="text-text-2" aria-hidden="true">{t.commercial}</span>
  <Segmented
    label={t.commercial}
    options={ANSWERS.map((value) => ({ value, label: t[value] }))}
    value={measure.isCommercial ? "yes" : "no"}
    onselect={(answer) => (measure.isCommercial = answer === "yes")}
  />
  {#if measure.isCommercial}<p class="text-note text-text-3">{t.commercialNote}</p>{/if}
</div>
