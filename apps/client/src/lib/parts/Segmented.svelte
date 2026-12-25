<script lang="ts" generics="T extends string">
  import { move, type Option } from "./options";

  interface Props {
    label: string;
    options: readonly Option<T>[];
    value: T;
    onselect: (value: T) => void;
    disabled?: boolean;
  }

  const { label, options, value, onselect, disabled = false }: Props = $props();

  /** Room that each option needs, in `rem`. With less room the options stand one under the other. */
  const OPTION = 9;

  let group = $state<HTMLElement>();

  function onkeydown(event: KeyboardEvent): void {
    const from = options.findIndex((option) => option.value === value);
    const next = move(event.key, from, options.length, "x") ?? move(event.key, from, options.length, "y");
    const option = next === undefined ? undefined : options[next];
    if (next === undefined || !option || disabled) return;
    event.preventDefault();
    onselect(option.value);
    group?.querySelectorAll("button")[next]?.focus();
  }
</script>

<div
  bind:this={group}
  role="radiogroup"
  tabindex="-1"
  aria-label={label}
  aria-disabled={disabled || undefined}
  class={[
    "flex max-w-(--fits) flex-wrap gap-px overflow-hidden rounded-control border bg-rule",
    disabled ? "border-rule" : "border-rule-strong",
  ]}
  style:--fits="{options.length * OPTION}rem"
  {onkeydown}
>
  {#each options as option (option.value)}
    <button
      type="button"
      role="radio"
      aria-checked={option.value === value}
      tabindex={option.value === value ? 0 : -1}
      {disabled}
      class={[
        "min-h-[calc(var(--spacing-control)-2px)] grow basis-[calc((var(--fits)-100%-4px)*999)] border-b-2 px-3",
        "bg-surface pt-0.5 -outline-offset-2 enabled:hover:bg-hover disabled:text-text-3",
        option.value === value ? "border-b-accent text-text" : "border-b-transparent text-text-2",
      ]}
      onclick={() => {
        if (option.value !== value) onselect(option.value);
      }}
    >
      {option.label}
    </button>
  {/each}
</div>
