<script lang="ts">
  import X from "@lucide/svelte/icons/x";
  import type { ColumnRef, FileView, Filter, Keep } from "$lib/backend/file";
  import IconButton from "$lib/parts/IconButton.svelte";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { columnName, columnOf, columnOptions, isSameColumn, keyOf } from "./columns";
  import type { Connection } from "./connection.svelte";
  import TextMap from "./TextMap.svelte";

  interface Props {
    connection: Connection;
    file: FileView;
  }

  const { connection, file }: Props = $props();

  const NONE = "";
  /** Columns that can leave out rows, as the core limits them. */
  const MOST_FILTERS = 10;
  const KEEPS = ["keep", "leave_out"] as const;

  const t = $derived(words.t.file);
  const { filters, totals, equal_rows } = $derived(file.mapping);
  const options = $derived([
    { value: "keep", label: t.texts.keep },
    { value: "leave_out", label: t.texts.leaveOut },
  ]);
  const free = $derived(
    columnOptions(file, [], words).filter(
      ({ value }) => !filters.some(({ column }) => keyOf(column) === value),
    ),
  );
  /** The rows that the core counted, without the parts that are empty. */
  const counts = $derived(
    (
      [
        "rows",
        "totals",
        "equal",
        "without_date",
        "filtered",
        "other_categories",
        "other_periods",
        "used",
      ] as const
    )
      .map((part) => ({ part, count: file.report[part] }))
      .filter(({ part, count }) => count > 0 || part === "rows" || part === "used"),
  );

  function unknownIn({ findings }: FileView, column: ColumnRef): readonly (readonly [string, number])[] {
    return findings.flatMap(({ finding }) =>
      finding.kind === "unknown_filter_texts" && isSameColumn(finding.column, column) ? finding.texts : [],
    );
  }

  /** Changes the list of columns that leave out rows. */
  const change = (next: (filters: readonly Filter[], file: FileView) => readonly Filter[]): Promise<void> =>
    connection.choose((file) => ({ kind: "filters", filters: next(file.mapping.filters, file) }));

  const answer = (
    column: ColumnRef,
    texts: (file: FileView) => Readonly<Record<string, Keep>>,
  ): Promise<void> =>
    change((filters, file) =>
      filters.map((filter) =>
        isSameColumn(filter.column, column)
          ? { ...filter, texts: { ...filter.texts, ...texts(file) } }
          : filter,
      ),
    );

  /** The core sends the texts in parts, so one answer can bring more of them. */
  async function leaveOut(column: ColumnRef): Promise<void> {
    while (unknownIn(file, column).length > 0 && connection.problem === undefined) {
      await answer(column, (file) =>
        Object.fromEntries(unknownIn(file, column).map(([text]) => [text, "leave_out" as const])),
      );
    }
  }
</script>

{#snippet keepSelect(kind: "totals" | "equal_rows", value: Keep)}
  <Select
    label={t.chosen[kind]}
    options={KEEPS.map((keep) => ({ value: keep, label: t.answers[keep] }))}
    {value}
    onselect={(keep) => void connection.choose(() => ({ kind, keep }))}
  />
{/snippet}

{#each filters as { column, texts } (keyOf(column))}
  <div class="mt-5">
    <div class="flex items-center justify-between gap-2">
      <h3 class="min-w-0 font-semibold wrap-break-word">{columnName(column, file, words)}</h3>
      <IconButton
        label={t.removeFilter(columnName(column, file, words))}
        icon={X}
        onclick={() =>
          void change((filters) => filters.filter((filter) => !isSameColumn(filter.column, column)))}
      />
    </div>
    <TextMap
      label={columnName(column, file, words)}
      known={texts}
      unknown={unknownIn(file, column)}
      {options}
      onselect={(text: string, keep: string) => {
        void answer(column, () => ({ [text]: keep === "keep" ? "keep" : "leave_out" }));
      }}
      onleave={() => void leaveOut(column)}
    />
  </div>
{/each}
<div class="@container mt-4">
  <div class="grid items-start gap-4 @sm:grid-cols-2 @3xl:grid-cols-3">
    {#if totals !== null}{@render keepSelect("totals", totals)}{/if}
    {#if equal_rows !== null}{@render keepSelect("equal_rows", equal_rows)}{/if}
    {#if filters.length < MOST_FILTERS && free.length > 0}
      <Select
        label={t.filter}
        options={[{ value: NONE, label: t.choose }, ...free]}
        value={NONE}
        onselect={(key: string) => {
          const column = columnOf(file, key);
          if (column) void change((filters) => [...filters, { column, texts: {} }]);
        }}
      />
    {/if}
  </div>
</div>
<dl class="mt-5 grid w-fit grid-cols-[auto_auto] gap-x-8 gap-y-1">
  {#each counts as { part, count } (part)}
    <dt class={part === "used" ? "font-semibold" : "text-text-2"}>{t.report[part]}</dt>
    <dd class={["text-right tabular-nums", part === "used" && "font-semibold"]}>
      {words.format.count(count)}
    </dd>
  {/each}
</dl>
