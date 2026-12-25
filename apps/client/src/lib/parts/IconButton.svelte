<script lang="ts">
  import type { Component } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import { tooltip } from "./tooltip";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class" | "aria-label"> {
    /** Name of the action. It is also the note beside the button. */
    label: string;
    icon: Component<{ size?: number | string }>;
  }

  const { label, icon: Icon, ...rest }: Props = $props();
</script>

<button
  {...rest}
  {@attach tooltip(label)}
  type="button"
  aria-label={label}
  class="inline-flex size-control shrink-0 items-center justify-center rounded-control text-text-2 enabled:hover:bg-hover enabled:hover:text-text disabled:text-text-3"
>
  <Icon size="1rem" />
</button>
