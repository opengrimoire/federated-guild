<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLInputAttributes, "class" | "id" | "value"> {
    label: string;
    value: string;
    /** The label is only for screen readers, because the place of the field already says it. */
    labelHidden?: boolean;
    /** A unit after the text, for example a currency. */
    unit?: string;
    /** Help under the field. */
    note?: string | undefined;
    /** What is wrong with the text. It takes the place of the note. */
    error?: string | undefined;
    attach?: Attachment<HTMLInputElement>;
  }

  let {
    label,
    value = $bindable(),
    labelHidden = false,
    unit,
    note,
    error,
    attach,
    type = "text",
    ...rest
  }: Props = $props();

  const id = $props.id();
  const help = $derived(error ?? note);
</script>

<div class="grid gap-1">
  <label for={id} class={labelHidden ? "sr-only" : "text-text-2"}>{label}</label>
  <div
    class={[
      "flex min-h-control items-center gap-2 rounded-control border bg-surface px-2",
      "focus-within:border-accent has-disabled:border-rule has-disabled:text-text-3",
      error === undefined ? "border-rule-strong" : "border-problem",
    ]}
  >
    <input
      {...rest}
      {@attach attach}
      {id}
      {type}
      bind:value
      class="w-full min-w-0 self-stretch bg-transparent placeholder:text-text-3"
      autocomplete="off"
      spellcheck="false"
      aria-invalid={error === undefined ? undefined : true}
      aria-describedby={help === undefined ? undefined : `${id}-help`}
    />
    {#if unit !== undefined}<span class="shrink-0 text-note text-text-2">{unit}</span>{/if}
  </div>
  {#if help !== undefined}
    <p id="{id}-help" class={["text-note", error === undefined ? "text-text-3" : "text-problem"]}>{help}</p>
  {/if}
</div>
