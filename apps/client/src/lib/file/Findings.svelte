<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Info from "@lucide/svelte/icons/info";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import type { Answer, FileView, Finding, NumberSource } from "$lib/backend/file";
  import type { Study } from "$lib/backend/study";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { Connection } from "./connection.svelte";
  import { canChooseMark, findingsAt, findingSentence, isOpen, ordersOf, type Place } from "./findings";

  interface Props {
    connection: Connection;
    file: FileView;
    study: Study;
    place: Place;
  }

  const { connection, file, study, place }: Props = $props();

  const t = $derived(words.t.file.answers);
  const views = $derived(
    findingsAt(place, study, file).map((view) => ({
      ...view,
      isOpen: isOpen(view),
      sentence: findingSentence(view.finding, study, file, words),
      choices: view.is_confirmed ? [] : choicesOf(view.finding),
    })),
  );

  interface Choice {
    readonly label: string;
    readonly answer: (file: FileView) => Answer | undefined;
  }

  type ColumnSource = Extract<NumberSource, { readonly kind: "column" }>;

  /** Changes how the app reads the column of a number. */
  const change =
    (field: string, next: Partial<ColumnSource>) =>
    ({ mapping }: FileView): Answer | undefined => {
      const source = mapping.fields[field]?.source;
      return source?.kind === "column" ? { kind: "field", field, source: { ...source, ...next } } : undefined;
    };

  /** The answers that a finding offers, besides "that is right". */
  function choicesOf(finding: Finding): readonly Choice[] {
    switch (finding.kind) {
      case "mixed_numbers":
        if (!canChooseMark(finding.point, finding.comma)) return [];
      // falls through
      case "unclear_numbers":
        return (["point", "comma"] as const).map((mark) => ({
          label: t[mark],
          answer: change(finding.field, { mark }),
        }));
      case "dashes":
        return (["zero", "missing"] as const).map((dash) => ({
          label: t[dash],
          answer: change(finding.field, { dash }),
        }));
      case "factor":
        return [
          { label: t.multiply(finding.factor), answer: change(finding.field, { factor: finding.factor }) },
        ];
      case "unclear_dates":
        return ordersOf(finding.example).map((order) => ({
          label: words.t.file.orders[order],
          answer: ({ mapping: { date } }) =>
            date?.kind === "column" ? { kind: "date", source: { ...date, order } } : undefined,
        }));
      case "maybe_totals":
      case "equal_rows": {
        const kind = finding.kind === "equal_rows" ? "equal_rows" : "totals";
        return (["keep", "leave_out"] as const).map((keep) => ({
          label: t[keep],
          answer: () => ({ kind, keep }),
        }));
      }
      case "cancelled":
        return [
          {
            label: t.chooseRows,
            answer: ({ mapping }) => ({
              kind: "filters",
              filters: [...mapping.filters, { column: finding.column, texts: {} }],
            }),
          },
        ];
      default:
        return [];
    }
  }
</script>

{#if views.length > 0}
  <ul class="grid gap-3">
    {#each views as { finding, need, is_confirmed, isOpen, sentence, choices } (JSON.stringify(finding))}
      <!-- The button to go on puts the focus on the first one that waits. -->
      <li class="flex items-start gap-2 outline-none" data-open={isOpen || undefined} tabindex="-1">
        {#if is_confirmed}
          <Check size="1rem" class="mt-0.5 shrink-0 text-text-2" />
        {:else if isOpen}
          <TriangleAlert size="1rem" class="mt-0.5 shrink-0 text-problem" />
        {:else}
          <Info size="1rem" class="mt-0.5 shrink-0 text-text-2" />
        {/if}
        <div class="min-w-0">
          <p class={["max-w-prose wrap-break-word", !isOpen && "text-text-2"]}>{sentence}</p>
          {#if is_confirmed}
            <p class="sr-only">{t.confirmed}</p>
          {:else if choices.length > 0 || need === "confirm"}
            <div class="mt-2 flex flex-wrap gap-2">
              {#each choices as { label, answer } (label)}
                <Button onclick={() => void connection.choose(answer)}>{label}</Button>
              {/each}
              {#if need === "confirm"}
                <Button onclick={() => void connection.choose(() => ({ kind: "confirm", finding }))}>
                  {t.confirm}
                </Button>
              {/if}
            </div>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{/if}
