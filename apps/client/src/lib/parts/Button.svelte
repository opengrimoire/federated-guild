<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class"> {
    children: Snippet;
    /** `main` is the one action of a surface. `quiet` has no border. */
    kind?: "main" | "plain" | "quiet";
    /** The action runs. The button keeps its label, its width and the focus. */
    pending?: boolean;
    /** Gives the element to a parent, for example to place a menu beside it. */
    attach?: Attachment<HTMLButtonElement>;
  }

  const { children, kind = "plain", pending = false, attach, onclick, ...rest }: Props = $props();

  const KINDS = {
    main: "border border-transparent bg-accent text-on-accent font-semibold",
    plain: "border border-rule-strong enabled:hover:bg-hover",
    quiet: "enabled:hover:bg-hover",
  };
</script>

<button
  {...rest}
  {@attach attach}
  type="button"
  aria-disabled={pending || undefined}
  aria-busy={pending || undefined}
  class={[
    "inline-flex min-h-control items-center justify-center gap-2 rounded-control px-3 py-1 text-center",
    "disabled:border-rule disabled:bg-transparent disabled:font-normal disabled:text-text-3",
    "aria-busy:cursor-progress aria-busy:opacity-60",
    KINDS[kind],
  ]}
  onclick={(event) => {
    if (!pending) onclick?.(event);
  }}
>
  {@render children()}
</button>
