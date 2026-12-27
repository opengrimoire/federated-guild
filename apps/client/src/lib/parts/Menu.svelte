<script module lang="ts">
  /** One action of a menu. */
  export interface MenuItem {
    readonly label: string;
    readonly onselect: () => void;
    /** Why the action is not possible now. The item stays visible. */
    readonly unavailable?: string;
  }
</script>

<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Button from "./Button.svelte";
  import { FirstLetters, move } from "./options";
  import Popover from "./Popover.svelte";

  interface Props {
    label: string;
    items: readonly MenuItem[];
    kind?: "main" | "plain" | "quiet";
    disabled?: boolean;
    pending?: boolean;
  }

  const { label, items, kind = "plain", disabled = false, pending = false }: Props = $props();

  const letters = new FirstLetters();
  let button = $state<HTMLButtonElement>();
  let list = $state<HTMLElement>();
  let open = $state(false);

  /** Opens the list, for a key of the page. */
  export function show(): void {
    if (!disabled && !pending) open = true;
  }

  const entries = (): HTMLElement[] => [...(list?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];

  function onkeydown(event: KeyboardEvent): void {
    const from = entries().findIndex((entry) => entry === document.activeElement);
    if (event.key === "Tab") {
      open = false;
      return;
    }
    const next = letters.accepts(event)
      ? letters.find(
          event,
          items.map((item) => item.label),
          from,
        )
      : move(event.key, from, items.length, "y");
    if (next === undefined) return;
    event.preventDefault();
    entries()[next]?.focus();
  }

  function run(item: MenuItem): void {
    if (item.unavailable !== undefined) return;
    open = false;
    item.onselect();
  }

  function focusFirst(element: HTMLElement): void {
    list = element;
    entries()[0]?.focus({ preventScroll: true });
  }
</script>

<Button
  attach={(element) => {
    button = element;
  }}
  {kind}
  {disabled}
  {pending}
  aria-haspopup="menu"
  aria-expanded={open}
  onclick={() => (open = !open)}
  onkeydown={(event) => {
    if (event.key !== "ArrowDown" || open || pending) return;
    event.preventDefault();
    open = true;
  }}
>
  {label}<ChevronDown size="0.875rem" class="shrink-0" />
</Button>

{#if open && button}
  <Popover anchor={button} {label} takesFocus={false} onclose={() => (open = false)}>
    <div {@attach focusFirst} role="menu" aria-label={label} tabindex="-1" {onkeydown}>
      {#each items as item (item.label)}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          aria-disabled={item.unavailable === undefined ? undefined : true}
          class="block min-h-row w-full rounded-control px-3 py-1 text-left -outline-offset-2 not-aria-disabled:hover:bg-hover focus:bg-hover aria-disabled:cursor-default aria-disabled:text-text-3"
          onclick={() => {
            run(item);
          }}
        >
          {item.label}
          {#if item.unavailable !== undefined}<span class="block text-note">{item.unavailable}</span>{/if}
        </button>
      {/each}
    </div>
  </Popover>
{/if}
