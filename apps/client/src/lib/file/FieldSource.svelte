<script lang="ts">
  import type { FileView, NumberSource } from "$lib/backend/file";
  import type { Field } from "$lib/backend/study";
  import Select from "$lib/parts/Select.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { columnOf, columnOptions, examplesOf, keyOf } from "./columns";
  import type { Connection } from "./connection.svelte";

  interface Props {
    connection: Connection;
    file: FileView;
    field: Field;
  }

  const { connection, file, field }: Props = $props();

  const NONE = "";
  const ROWS = "rows";
  /** The form of a factor that the core accepts. */
  const FACTOR = /^\d{1,12}(?:\.\d{1,12})?$/u;
  const SAME = "1";

  const t = $derived(words.t.file);
  const source = $derived(file.mapping.fields[field.id]?.source);
  const column = $derived(source?.kind === "column" ? source : undefined);
  const value = $derived(source === undefined ? NONE : column ? keyOf(column.column) : ROWS);
  const options = $derived([
    ...(value === NONE ? [{ value: NONE, label: t.choose }] : []),
    ...columnOptions(file, file.suggested[field.id] ?? [], words),
    // Only a sum can count: the average of rows that count as one is always one.
    ...(field.combine === "sum" || value === ROWS ? [{ value: ROWS, label: t.countRows }] : []),
  ]);

  let factor = $derived(column?.factor ?? SAME);
  const isWrong = $derived(!FACTOR.test(factor.trim()) || Number(factor) === 0);

  function answer(source: NumberSource): void {
    void connection.choose(() => ({ kind: "field", field: field.id, source }));
  }

  function choose(key: string): void {
    const next = columnOf(file, key);
    if (key === ROWS) answer({ kind: "rows" });
    else if (next) answer({ kind: "column", column: next, mark: null, factor: SAME, dash: null });
  }

  function multiply(): void {
    if (column && !isWrong && factor.trim() !== column.factor) answer({ ...column, factor: factor.trim() });
  }
</script>

<Select label={field.label} labelHidden {options} {value} onselect={choose} />
{#if column}
  <p class="text-note wrap-anywhere text-text-2">{examplesOf(file, column.column)}</p>
  <div class="grid items-start gap-4 @md:grid-cols-3">
    <TextField
      label={t.factor}
      note={t.factorNote}
      inputmode="decimal"
      error={isWrong ? t.factorError : undefined}
      bind:value={factor}
      onchange={multiply}
    />
    {#if column.mark !== null}
      <Select
        label={t.chosen.mark}
        options={(["point", "comma"] as const).map((mark) => ({ value: mark, label: t.answers[mark] }))}
        value={column.mark}
        onselect={(mark) => {
          answer({ ...column, mark });
        }}
      />
    {/if}
    {#if column.dash !== null}
      <Select
        label={t.chosen.dash}
        options={(["zero", "missing"] as const).map((dash) => ({ value: dash, label: t.answers[dash] }))}
        value={column.dash}
        onselect={(dash) => {
          answer({ ...column, dash });
        }}
      />
    {/if}
  </div>
{/if}
