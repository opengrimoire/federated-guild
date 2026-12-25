<script lang="ts">
  import type { Answer, FileView } from "$lib/backend/file";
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
  const unknown = $derived(unknownIn(file, segment.id));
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

  /** The texts of a column that the study does not know yet. */
  function unknownIn({ findings }: FileView, id: string): readonly (readonly [string, number])[] {
    return findings.flatMap(({ finding }) =>
      finding.kind === "unknown_texts" && finding.segment === id ? finding.texts : [],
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
  function answer(
    { mapping }: FileView,
    id: string,
    texts: Readonly<Record<string, string | null>>,
  ): Answer | undefined {
    const now = mapping.segments[id];
    return now?.kind === "column"
      ? { kind: "segment", segment: id, source: { ...now, texts: { ...now.texts, ...texts } } }
      : undefined;
  }

  function leaveOut(): Promise<void> {
    const { id } = segment;
    return connection.chooseForTexts(
      (file) => unknownIn(file, id).map(([text]) => text),
      (file, texts) => answer(file, id, Object.fromEntries(texts.map((text) => [text, null]))),
    );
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
          const answered = { [text]: level === LEAVE_OUT ? null : level.slice(LEVEL.length) };
          void connection.choose((file) => answer(file, segment.id, answered));
        }}
        onleave={() => void leaveOut()}
      />
    {/key}
  {/if}
{/if}
