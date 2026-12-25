<script lang="ts">
  import type { FileView } from "$lib/backend/file";
  import type { Study } from "$lib/backend/study";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { columnName } from "./columns";
  import { isOpen } from "./findings";

  interface Props {
    study: Study;
    /** The file that is connected now. */
    file: FileView | undefined;
    isChoosing: boolean;
    onchoose: () => void;
    onconnect: () => void;
  }

  const { study, file, isChoosing, onchoose, onconnect }: Props = $props();

  const t = $derived(words.t.study);
  const texts = $derived(words.t.file);
  const missing = $derived(file?.findings.filter(isOpen).length ?? 0);
  /** The column behind each part of the study. */
  const uses = $derived(file ? usesOf(file) : []);

  function usesOf(file: FileView): readonly { readonly label: string; readonly column: string }[] {
    const { date, fields, segments } = file.mapping;
    const name = (column: Parameters<typeof columnName>[0]): string => columnName(column, file, words);
    const dates =
      date?.kind === "column" ? [date.column] : date ? [date.year, date.month, date.day ?? []].flat() : [];
    return [
      { label: texts.date, column: words.format.list(dates.map(name)) },
      ...study.fields.map(({ id, label }) => {
        const source = fields[id]?.source;
        const column =
          source === undefined ? "" : source.kind === "column" ? name(source.column) : texts.countRows;
        return { label, column };
      }),
      ...study.segments.map(({ id, label, levels }) => {
        const source = segments[id];
        if (source === undefined) return { label, column: "" };
        if (source.kind === "column") return { label, column: name(source.column) };
        const level = levels.find((known) => known.id === source.level);
        return { label, column: texts.allRows(level?.label ?? "") };
      }),
    ].filter(({ column }) => column !== "");
  }
</script>

{#if file}
  <dl class="grid gap-x-8 sm:grid-cols-[10rem_1fr] sm:gap-y-3">
    <dt class="text-text-2">{t.file}</dt>
    <dd class="min-w-0 wrap-anywhere max-sm:mb-3">{file.name}</dd>
    {#each uses as { label, column } (label)}
      <dt class="wrap-break-word text-text-2">{label}</dt>
      <dd class="min-w-0 wrap-anywhere max-sm:mb-3">{column}</dd>
    {/each}
  </dl>
  {#if missing > 0}<p class="mt-3">{texts.missing(missing, words.format.count(missing))}.</p>{/if}
  <div class="mt-3 flex flex-wrap gap-2">
    <Button kind={file.is_ready ? "plain" : "main"} onclick={onconnect}>{t.change}</Button>
    <Button pending={isChoosing} onclick={onchoose}>{texts.other}</Button>
  </div>
{:else}
  <p class="max-w-prose">{t.noFile}</p>
  <div class="mt-3"><Button kind="main" pending={isChoosing} onclick={onchoose}>{texts.open}</Button></div>
{/if}
