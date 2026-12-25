<script lang="ts">
  import type { ColumnRef, FileView } from "$lib/backend/file";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { columnOf, columnOptions, examplesOf, keyOf } from "./columns";
  import type { Connection } from "./connection.svelte";
  import { ordersOf } from "./findings";

  interface Props {
    connection: Connection;
    file: FileView;
  }

  const { connection, file }: Props = $props();

  const NONE = "";
  const PARTS = "parts";

  const t = $derived(words.t.file);
  const source = $derived(file.mapping.date);
  const columns = $derived(columnOptions(file, file.dates, words));

  /** Columns with the year, the month and the day, until the core can use them. */
  type Part = "year" | "month" | "day";
  let parts = $state.raw<Partial<Record<Part, ColumnRef>>>();
  const chosenParts = $derived(parts ?? (source?.kind === "parts" ? partsOf(source) : undefined));

  function partsOf({ year, month, day }: { year: ColumnRef; month: ColumnRef; day: ColumnRef | null }) {
    return { year, month, ...(day && { day }) };
  }

  const value = $derived(chosenParts ? PARTS : source?.kind === "column" ? keyOf(source.column) : NONE);

  function choose(key: string): void {
    parts = key === PARTS ? {} : undefined;
    const column = columnOf(file, key);
    if (column) {
      void connection.choose(() => ({ kind: "date", source: { kind: "column", column, order: null } }));
    }
  }

  async function choosePart(part: Part, key: string): Promise<void> {
    const next = { ...chosenParts, [part]: columnOf(file, key) };
    parts = next;
    const { year, month, day } = next;
    if (!year || !month) return;
    await connection.choose(() => ({
      kind: "date",
      source: { kind: "parts", year, month, day: day ?? null },
    }));
    // The answer of the core has the columns now.
    if (parts === next) parts = undefined;
  }

  const without = (label: string) => ({ value: NONE, label });
</script>

<Select
  label={t.date}
  labelHidden
  options={[...(value === NONE ? [without(t.choose)] : []), ...columns, { value: PARTS, label: t.parts }]}
  {value}
  onselect={choose}
/>
{#if chosenParts}
  <div class="grid items-start gap-4 @md:grid-cols-3">
    {#each ["year", "month", "day"] as const as part (part)}
      <Select
        label={t[part]}
        options={[without(part === "day" ? t.noDay : t.choose), ...columns]}
        value={chosenParts[part] ? keyOf(chosenParts[part]) : NONE}
        onselect={(key: string) => void choosePart(part, key)}
      />
    {/each}
  </div>
{:else if source?.kind === "column"}
  <p class="text-note wrap-anywhere text-text-2">{examplesOf(file, source.column)}</p>
  {#if source.order !== null}
    <Select
      label={t.chosen.order}
      options={ordersOf({ line: 0, text: examplesOf(file, source.column) }).map((order) => ({
        value: order,
        label: t.orders[order],
      }))}
      value={source.order}
      onselect={(order) => void connection.choose(() => ({ kind: "date", source: { ...source, order } }))}
    />
  {/if}
{/if}
