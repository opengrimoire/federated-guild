<script lang="ts">
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { type Template, TEMPLATES } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    onselect: (template: Template) => void;
  }

  const { onselect }: Props = $props();
</script>

<ul class="mt-4 max-w-xl border-t border-rule">
  {#each TEMPLATES as template (template)}
    <li class="border-b border-rule">
      <button
        type="button"
        class="flex min-h-control w-full items-center justify-between gap-4 px-2 py-2 text-left -outline-offset-2 hover:bg-hover"
        onclick={() => {
          onselect(template);
        }}
      >
        <span>
          <span class="block">{words.t.templates[template].name}</span>
          {#if words.t.templates[template].start}<span class="block text-note text-text-2">
              {words.t.templates[template].start.title}
            </span>{/if}
        </span>
        <ChevronRight size="1rem" class="shrink-0 text-text-2" />
      </button>
    </li>
  {/each}
</ul>
