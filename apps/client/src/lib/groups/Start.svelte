<script lang="ts">
  import type { Shell } from "$lib/app/shell";
  import RestoreForm from "$lib/copies/RestoreForm.svelte";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import JoinForm from "./JoinForm.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t);
</script>

{#snippet heading(text: string)}
  <h2 class="mb-3 border-b border-rule-strong pb-1.5 text-section font-semibold">{text}</h2>
{/snippet}

<section class="mt-6">
  {@render heading(t.join.title)}
  <p class="mb-3 max-w-prose">{t.join.why}</p>
  <JoinForm {app} />
</section>
<section class="mt-8">
  {@render heading(t.create.title)}
  <p class="mb-3 max-w-prose">{t.create.who}</p>
  <Button
    onclick={() => {
      app.open({ area: "groups", page: "create" });
    }}
  >
    {t.create.title}
  </Button>
</section>
<section class="mt-8">
  {@render heading(t.copies.back)}
  <RestoreForm {app} />
</section>
