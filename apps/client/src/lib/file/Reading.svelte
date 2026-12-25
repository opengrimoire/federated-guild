<script lang="ts">
  import { DELIMITERS, ENCODINGS } from "$lib/backend";
  import type { Choices, FileView } from "$lib/backend/file";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { Connection } from "./connection.svelte";

  interface Props {
    connection: Connection;
    file: FileView;
  }

  const { connection, file }: Props = $props();

  const NO_HEADER = "none";

  const t = $derived(words.t.file);
  const headerLine = $derived(file.header.kind === "line" ? file.header.line : undefined);
  const lines = $derived.by(() => {
    const lines = file.lines.map(({ line }) => line);
    return headerLine === undefined || lines.includes(headerLine) ? lines : [...lines, headerLine];
  });

  const read = (choice: Partial<Choices>): void => {
    void connection.choose(({ mapping }) => ({ kind: "read", choices: { ...mapping.choices, ...choice } }));
  };
</script>

<div class="@container">
  <div class="grid items-start gap-4 @md:grid-cols-2 @3xl:grid-cols-3">
    {#if file.format.kind === "text"}
      <Select
        label={t.encoding}
        options={ENCODINGS.map((value) => ({ value, label: t.encodings[value] }))}
        value={file.format.encoding}
        onselect={(encoding) => {
          read({ encoding });
        }}
      />
      <Select
        label={t.delimiter}
        options={DELIMITERS.map((value) => ({ value, label: t.delimiters[value] }))}
        value={file.format.delimiter}
        onselect={(delimiter) => {
          read({ delimiter });
        }}
      />
    {:else}
      <Select
        label={t.sheet}
        options={file.format.sheets.map(({ name }) => ({ value: name, label: name }))}
        value={file.format.sheet}
        onselect={(sheet) => {
          read({ sheet, header: null });
        }}
      />
    {/if}
    <Select
      label={t.header}
      options={[
        ...lines.map((line) => ({ value: String(line), label: t.headerLine(words.format.count(line)) })),
        { value: NO_HEADER, label: t.noHeader },
      ]}
      value={headerLine === undefined ? NO_HEADER : String(headerLine)}
      onselect={(value) => {
        read({ header: value === NO_HEADER ? { kind: "none" } : { kind: "line", line: Number(value) } });
      }}
    />
  </div>
</div>
<!-- A wide file scrolls here, so the keyboard needs to get here. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="mt-4 overflow-x-auto" role="region" aria-label={t.preview} tabindex="0">
  <table class="text-note">
    <tbody>
      {#each file.lines as { line, cells } (line)}
        <tr class={["border-b border-rule", line === headerLine && "bg-hover font-semibold"]}>
          <th scope="row" class="py-1 pr-4 text-right font-normal text-text-2 tabular-nums">
            {words.format.count(line)}
          </th>
          {#each cells as cell, index (index)}
            <td class="max-w-56 truncate py-1 pr-6">{cell}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
