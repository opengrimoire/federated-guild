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
    "inline-flex max-w-full flex-wrap overflow-hidden rounded-control border",
    disabled ? "border-rule" : "border-rule-strong",
  ]}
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
        "min-h-[calc(var(--spacing-control)-2px)] border-b-2 px-3 pt-0.5 -outline-offset-2 not-first:border-l",
        "border-l-rule enabled:hover:bg-hover disabled:text-text-3",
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
