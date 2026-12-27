<script lang="ts" generics="T extends string">
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { FirstLetters, move, type Option } from "./options";
  import Popover from "./Popover.svelte";

  interface Props {
    label: string;
    options: readonly Option<T>[];
    value: T;
    onselect: (value: T) => void;
    labelHidden?: boolean;
    disabled?: boolean;
    /** What is wrong with the choice. */
    error?: string | undefined;
  }

  const { label, options, value, onselect, labelHidden = false, disabled = false, error }: Props = $props();

  const id = $props.id();
  const letters = new FirstLetters();
  let field = $state<HTMLButtonElement>();
  let open = $state(false);
  let active = $state(0);

  const chosen = $derived(options.findIndex((option) => option.value === value));

  function show(): void {
    active = Math.max(chosen, 0);
    open = true;
  }

  function choose(index: number): void {
    open = false;
    const option = options[index];
    if (option && option.value !== value) onselect(option.value);
  }

  function onkeydown(event: KeyboardEvent): void {
    const { key } = event;
    if (letters.accepts(event)) {
      const labels = options.map((option) => option.label);
      const found = letters.find(event, labels, open ? active : chosen);
      if (!open) show();
      active = found ?? active;
    } else if (!open) {
      if (!["ArrowDown", "ArrowUp", "Enter", " "].includes(key)) return;
      show();
    } else if (key === "Enter" || key === " ") {
      choose(active);
    } else if (key === "Tab") {
      open = false;
      return;
    } else {
      const next = move(key, active, options.length, "y");
      if (next === undefined) return;
      active = next;
    }
    event.preventDefault();
  }

  /** Keeps the active option in view. */
  function follow(element: HTMLElement): void {
    if (element.dataset["active"] === "true") element.scrollIntoView({ block: "nearest" });
  }
</script>

<div class="grid gap-1">
  <span id="{id}-label" class={labelHidden ? "sr-only" : "text-text-2"}>{label}</span>
  <button
    bind:this={field}
    type="button"
    role="combobox"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-labelledby="{id}-label {id}-value"
    aria-activedescendant={open ? `${id}-${String(active)}` : undefined}
    aria-invalid={error === undefined ? undefined : true}
    aria-describedby={error === undefined ? undefined : `${id}-help`}
    {disabled}
    class={[
      "flex min-h-control min-w-0 items-center justify-between gap-2 rounded-control border px-2 text-left",
      "enabled:hover:bg-hover disabled:border-rule disabled:text-text-3",
      error === undefined ? "border-rule-strong" : "border-problem",
    ]}
    onclick={() => {
      if (open) open = false;
      else show();
    }}
    {onkeydown}
  >
    <span id="{id}-value" class="min-w-0 py-1 wrap-anywhere">{options[chosen]?.label ?? ""}</span>
    <ChevronDown size="0.875rem" class="shrink-0 text-text-2" />
  </button>
  {#if error !== undefined}<p id="{id}-help" class="text-note text-problem">{error}</p>{/if}
</div>

{#if open && field}
  <Popover anchor={field} {label} takesFocus={false} onclose={() => (open = false)}>
    <ul
      id="{id}-list"
      role="listbox"
      aria-labelledby="{id}-label"
      class="min-w-[calc(var(--anchor-width)-10px)]"
    >
      {#each options as option, index (option.value)}
        <!-- The field keeps the focus and handles the keys. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          {@attach follow}
          id="{id}-{index}"
          role="option"
          aria-selected={index === chosen}
          data-active={index === active}
          class="flex min-h-row cursor-pointer items-center gap-2 rounded-control py-1 pr-3 pl-1 data-[active=true]:bg-hover"
          onpointermove={() => (active = index)}
          onpointerdown={(event) => {
            event.preventDefault();
          }}
          onclick={() => {
            choose(index);
          }}
        >
          <span class="w-4 shrink-0 text-accent">
            {#if index === chosen}<Check size="0.875rem" />{/if}
          </span>
          {option.label}
        </li>
      {/each}
    </ul>
  </Popover>
{/if}
