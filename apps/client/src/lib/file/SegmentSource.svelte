<script lang="ts">
  import type { FileView } from "$lib/backend/file";
  import type { Segment } from "$lib/backend/study";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { columnOf, columnOptions, examplesOf, keyOf } from "./columns";
  import type { Connection } from "./connection.svelte";
  import TextMap from "./TextMap.svelte";

  interface Props {
    connection: Connection;
    file: FileView;
    segment: Segment;
  }

  const { connection, file, segment }: Props = $props();

  const NONE = "";
  const LEAVE_OUT = "leave_out";
  /** An option of the study can have the same identifier as another value of the field. */
  const LEVEL = "level:";

  const t = $derived(words.t.file);
  const source = $derived(file.mapping.segments[segment.id]);
  const value = $derived(
    source === undefined ? NONE : source.kind === "column" ? keyOf(source.column) : LEVEL + source.level,
  );
  const options = $derived([
    ...(value === NONE ? [{ value: NONE, label: t.choose }] : []),
    ...columnOptions(file, file.suggested[segment.id] ?? [], words),
    ...segment.levels.map(({ id, label }) => ({ value: LEVEL + id, label: t.allRows(label) })),
  ]);
  const levels = $derived([
    ...segment.levels.map(({ id, label }) => ({ value: LEVEL + id, label })),
    { value: LEAVE_OUT, label: t.texts.leaveOut },
  ]);
  const unknown = $derived(unknownIn(file));
  const known = $derived(
    source?.kind === "column"
      ? Object.fromEntries(
          Object.entries(source.texts).map(([text, level]) => [
            text,
            level === null ? LEAVE_OUT : LEVEL + level,
          ]),
        )
      : {},
  );

  /** The texts of the column that the study does not know yet. */
  function unknownIn({ findings }: FileView): readonly (readonly [string, number])[] {
    return findings.flatMap(({ finding }) =>
      finding.kind === "unknown_texts" && finding.segment === segment.id ? finding.texts : [],
    );
  }

  function choose(key: string): void {
    const column = columnOf(file, key);
    void connection.choose(() => ({
      kind: "segment",
      segment: segment.id,
      source: column
        ? { kind: "column", column, texts: {} }
        : { kind: "constant", level: key.slice(LEVEL.length) },
    }));
  }

  /** Says what some texts are in the study. */
  function answer(texts: (file: FileView) => Readonly<Record<string, string | null>>): Promise<void> {
    return connection.choose((file) => {
      const now = file.mapping.segments[segment.id];
      return now?.kind === "column"
        ? {
            kind: "segment",
            segment: segment.id,
            source: { ...now, texts: { ...now.texts, ...texts(file) } },
          }
        : undefined;
    });
  }

  /** The core sends the texts in parts, so one answer can bring more of them. */
  async function leaveOut(): Promise<void> {
    let left = unknown.length;
    while (left > 0) {
      await answer((file) => Object.fromEntries(unknownIn(file).map(([text]) => [text, null])));
      if (connection.problem !== undefined) return;
      left = unknown.length;
    }
  }
</script>

<Select label={segment.label} labelHidden {options} {value} onselect={choose} />
{#if source?.kind === "column"}
  <p class="text-note wrap-anywhere text-text-2">{examplesOf(file, source.column)}</p>
  {#if unknown.length > 0 || Object.keys(known).length > 0}
    {#key value}
      <TextMap
        label={segment.label}
        {known}
        {unknown}
        options={levels}
        onselect={(text, level) => {
          void answer(() => ({ [text]: level === LEAVE_OUT ? null : level.slice(LEVEL.length) }));
        }}
        onleave={() => void leaveOut()}
      />
    {/key}
  {/if}
{/if}
