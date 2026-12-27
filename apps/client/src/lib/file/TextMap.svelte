<script lang="ts" module>
  import type { Option } from "$lib/parts/options";

  /** Value of a text without an answer. */
  export const UNANSWERED = "";
  /** Texts on screen before the person asks for more. */
  const STEP = 20;
</script>

<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    /** Name of the table for a screen reader. */
    label: string;
    /** The texts that have an answer. */
    known: Readonly<Record<string, string>>;
    /** The texts without one, with their rows. */
    unknown: readonly (readonly [text: string, rows: number])[];
    /** What a text can be in the study. */
    options: readonly Option<string>[];
    onselect: (text: string, value: string) => void;
    /** Leaves out every text without an answer. */
    onleave: () => void;
  }

  const { label, known, unknown, options, onselect, onleave }: Props = $props();

  const t = $derived(words.t.file.texts);
  let shown = $state(STEP);

  /** The texts in the order in which they came. An answer does not move its line. */
  let order: readonly string[] = [];
  /** Rows of the texts that had no answer when they came. */
  let counts: Readonly<Record<string, number>> = {};

  /** A text of a file can be equal to a name that every object has. */
  const own = <T,>(values: Readonly<Record<string, T>>, text: string): T | undefined =>
    Object.hasOwn(values, text) ? values[text] : undefined;

  const lines = $derived.by(() => {
    counts = { ...counts, ...Object.fromEntries(unknown) };
    // One text has one line, also when the core says it twice.
    const now = [...new Set([...unknown.map(([text]) => text), ...Object.keys(known)])];
    order = [...order.filter((text) => now.includes(text)), ...now.filter((text) => !order.includes(text))];
    return order.map((text) => ({ text, value: own(known, text) ?? UNANSWERED, rows: own(counts, text) }));
  });
  const hasRows = $derived(lines.some(({ rows }) => rows !== undefined));
  const open = $derived([{ value: UNANSWERED, label: t.choose }, ...options]);
</script>

<table class="w-full max-w-xl" aria-label={label}>
  <thead class="text-left text-note text-text-2">
    <tr class="border-b border-rule-strong">
      <th scope="col" class="py-1 pr-4 font-normal">{t.inFile}</th>
      {#if hasRows}<th scope="col" class="py-1 pr-4 text-right font-normal">{t.rows}</th>{/if}
      <th scope="col" class="w-1/2 py-1 font-normal">{t.use}</th>
    </tr>
  </thead>
  <tbody>
    {#each lines.slice(0, shown) as { text, value, rows } (text)}
      <tr class="border-b border-rule">
        <th scope="row" class="py-1 pr-4 text-left font-normal wrap-anywhere">{text || t.empty}</th>
        {#if hasRows}
          <td class="py-1 pr-4 text-right tabular-nums">
            {rows === undefined ? "" : words.format.count(rows)}
          </td>
        {/if}
        <td class="py-1">
          <Select
            label={text || t.empty}
            labelHidden
            options={value === UNANSWERED ? open : options}
            {value}
            onselect={(next: string) => {
              onselect(text, next);
            }}
          />
        </td>
      </tr>
    {/each}
  </tbody>
</table>
{#if lines.length > shown || unknown.length > 1}
  <div class="mt-3 flex flex-wrap gap-2">
    {#if lines.length > shown}<Button onclick={() => (shown += STEP)}>{t.more}</Button>{/if}
    {#if unknown.length > 1}<Button onclick={onleave}>{t.leaveOthers}</Button>{/if}
  </div>
{/if}
