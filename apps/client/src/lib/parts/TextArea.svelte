<script lang="ts">
  import type { HTMLTextareaAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLTextareaAttributes, "class" | "id" | "value"> {
    label: string;
    value: string;
    /** Help under the field. */
    note?: string | undefined;
    /** What is wrong with the text. It takes the place of the note. */
    error?: string | undefined;
  }

  let { label, value = $bindable(), note, error, rows = 2, ...rest }: Props = $props();

  const id = $props.id();
  const help = $derived(error ?? note);
</script>

<div class="grid gap-1">
  <label for={id} class="text-text-2">{label}</label>
  <textarea
    {...rest}
    {id}
    {rows}
    bind:value
    class={[
      "field-sizing-content max-h-60 w-full resize-none rounded-control border bg-surface px-2 py-1.5 outline-none",
      "focus:border-accent",
      error === undefined ? "border-rule-strong" : "border-problem",
    ]}
    aria-invalid={error === undefined ? undefined : true}
    aria-describedby={help === undefined ? undefined : `${id}-help`}></textarea>
  {#if help !== undefined}
    <p id="{id}-help" class={["text-note", error === undefined ? "text-text-3" : "text-problem"]}>{help}</p>
  {/if}
</div>
