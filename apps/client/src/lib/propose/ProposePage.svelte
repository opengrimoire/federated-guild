<script lang="ts">
  import X from "@lucide/svelte/icons/x";
  import { onMount, type Snippet, tick } from "svelte";
  import { Action, Answer } from "$lib/app/action.svelte";
  import Page from "$lib/app/Page.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import { type DraftCheck, ROWS, type Template } from "$lib/backend";
  import { PERIOD_UNITS, type PeriodUnit } from "$lib/format/period";
  import Button from "$lib/parts/Button.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import TextArea from "$lib/parts/TextArea.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { periodName } from "$lib/texts/periods";
  import { errorsOf } from "./errors";
  import { choices, MeasureForm, MOST_SEGMENTS, StudyForm } from "./form.svelte";
  import MeasureFields from "./MeasureFields.svelte";
  import Outcome from "./Outcome.svelte";
  import Templates from "./Templates.svelte";

  interface Props {
    app: Shell;
    /** The group that gets the study. */
    group: string;
    template?: Template | undefined;
  }

  const { app, group, template }: Props = $props();

  /** Milliseconds without a new letter until the core looks at the study. */
  const PAUSE = 300;
  /** Years before the newest period that a study can begin. */
  const YEARS = 10;

  const t = $derived(words.t.propose);
  const key = $derived(`${group} ${template ?? ""}`);
  const start = new Answer<StudyForm>();
  const check = new Answer<DraftCheck>();
  const action = new Action();
  let fields = $state<HTMLFormElement>();

  const form = $derived(start.value);
  const errors = $derived(form && errorsOf(form, check.value, words));
  const periods = $derived.by(() => {
    if (!form) return [];
    const newest = check.value?.newest ?? form.last;
    return choices(newest, [form.first, form.last], YEARS).map((value) => ({
      value,
      label: periodName(value, words),
    }));
  });

  async function begin(chosen: Template): Promise<StudyForm> {
    const form = new StudyForm(await app.backend.startDraft(group, chosen), words.t.templates[chosen].start);
    app.forms.set(key, form);
    return form;
  }

  onMount(() => {
    if (template === undefined) return;
    const known = app.forms.get(key);
    if (known) start.set(known);
    else void start.ask(() => begin(template));
  });

  $effect(() => {
    const draft = form?.draft;
    if (!form || !draft) return;
    const timer = setTimeout(() => void look(), check.value ? PAUSE : 0);
    return () => {
      clearTimeout(timer);
    };
  });

  /** Asks the core what is wrong with the study now. */
  async function look(): Promise<void> {
    const draft = form?.draft;
    if (!form || !draft) return;
    await check.ask(() => app.backend.checkDraft(group, draft));
    if (check.value) form.limitPeriods(check.value.newest);
  }

  async function propose(): Promise<void> {
    if (!form || action.isRunning) return;
    form.isTried = true;
    await look();
    const { draft } = form;
    if (!draft || check.problem !== undefined || (check.value?.problems.length ?? 1) > 0) {
      await tick();
      fields?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus();
      return;
    }
    await action.run(async () => {
      const study = await app.backend.propose(group, draft);
      app.forms.delete(key);
      app.finish({ area: "studies", page: "study", study });
    });
  }
</script>

{#snippet section(title: string, content: Snippet)}
  <section class="mt-8">
    <h2 class="border-b border-rule-strong pb-1.5 text-section font-semibold">{title}</h2>
    <div class="mt-4 grid gap-5">{@render content()}</div>
  </section>
{/snippet}

{#snippet removal(name: string, onclick: () => void)}
  <IconButton label={t.remove(name)} icon={X} {onclick} />
{/snippet}

{#snippet editor(form: StudyForm)}
  {#snippet question()}
    <TextArea label={t.question} error={errors?.title} rows={1} bind:value={form.title} />
    <TextArea label={t.purpose} error={errors?.purpose} bind:value={form.purpose} />
  {/snippet}
  {#snippet numbers()}
    <Select
      label={t.row}
      options={ROWS.map((value) => ({ value, label: t.rows[value] }))}
      value={form.row}
      onselect={(row) => (form.row = row)}
    />
    {#each form.measures as measure, index (measure)}
      {#if form.measures.length > 1}
        <div class="flex items-center justify-between border-t border-rule pt-3">
          <h3 class="font-semibold wrap-break-word">{measure.label || t.newNumber}</h3>
          {@render removal(measure.label || t.newNumber, () => form.measures.splice(index, 1))}
        </div>
      {/if}
      <MeasureFields {measure} row={form.row} errors={errors?.measures[index]} />
    {/each}
    <div>
      <Button onclick={() => form.measures.push(new MeasureForm())}>{t.addNumber}</Button>
    </div>
  {/snippet}
  {#snippet categories()}
    {#each form.segments as segment, index (segment)}
      <div class="grid gap-5 border-b border-rule pb-5">
        <div class="flex items-start gap-2">
          <div class="min-w-0 flex-1">
            <TextField label={t.category} error={errors?.segments[index]?.label} bind:value={segment.label} />
          </div>
          <div class="mt-6">
            {@render removal(segment.label || t.categories, () => form.segments.splice(index, 1))}
          </div>
        </div>
        <TextArea
          label={t.levels}
          note={t.levelsNote}
          error={errors?.segments[index]?.levels}
          rows={3}
          bind:value={segment.lines}
        />
      </div>
    {/each}
    {#if form.segments.length < MOST_SEGMENTS}
      <div>
        <Button
          onclick={() => {
            form.addSegment();
          }}
        >
          {t.addCategory}
        </Button>
      </div>
    {/if}
  {/snippet}
  {#snippet time()}
    <div class="grid gap-1">
      <span class="text-text-2" aria-hidden="true">{t.unitOfTime}</span>
      <Segmented
        label={t.unitOfTime}
        options={PERIOD_UNITS.map((value) => ({ value, label: t.units[value] }))}
        value={form.periodUnit}
        onselect={(unit: PeriodUnit) => {
          form.setPeriodUnit(unit);
        }}
      />
    </div>
    <div class="grid items-start @sm:grid-cols-2 gap-4">
      <Select
        label={t.first}
        options={periods}
        value={form.first}
        onselect={(first) => (form.first = first)}
      />
      <Select
        label={t.last}
        options={periods}
        value={form.last}
        error={errors?.periods}
        onselect={(last) => (form.last = last)}
      />
    </div>
  {/snippet}
  {#snippet participation()}
    <TextField
      label={t.group}
      note={check.value && t.groupNote(words.format.count(check.value.members))}
      error={errors?.group}
      inputmode="numeric"
      bind:value={form.minGroup}
    />
    <TextField
      label={t.decision}
      error={errors?.decision}
      inputmode="numeric"
      bind:value={form.decisionDays}
    />
    <TextField
      label={t.exchange}
      note={t.exchangeNote}
      error={errors?.exchange}
      inputmode="numeric"
      bind:value={form.exchangeHours}
    />
  {/snippet}
  <div class="@container mt-6">
    <div class="grid gap-x-12 gap-y-8 @3xl:grid-cols-[minmax(0,1fr)_17rem]">
      <form
        bind:this={fields}
        onsubmit={(event) => {
          event.preventDefault();
        }}
      >
        <div class="grid gap-5">{@render question()}</div>
        {@render section(t.numbers, numbers)}
        {@render section(t.categories, categories)}
        {@render section(t.time, time)}
        {@render section(t.participation, participation)}
      </form>
      <aside class="@3xl:sticky @3xl:top-0 @3xl:row-span-2 @3xl:self-start" aria-label={t.outcome.label}>
        <Outcome {form} check={check.value} />
      </aside>
      <div class="grid justify-items-start gap-3">
        {#each errors?.study ?? [] as sentence (sentence)}<Notice>{sentence}</Notice>{/each}
        <Button kind="main" pending={action.isRunning} onclick={() => void propose()}>{t.propose}</Button>
        <Problem fault={action.problem ?? check.problem} />
      </div>
    </div>
  </div>
{/snippet}

<Page {app} title={template === undefined ? t.title : words.t.templates[template].name} isStep>
  {#if template === undefined}
    <Templates
      onselect={(chosen) => {
        app.open({ area: "groups", page: "propose", group, template: chosen });
      }}
    />
  {:else if form}
    {@render editor(form)}
  {:else if start.problem !== undefined}
    <div class="mt-4"><Problem fault={start.problem} /></div>
  {:else}
    <div class="mt-6"><TableShape label={words.t.loading} rows={4} columns={1} /></div>
  {/if}
</Page>
