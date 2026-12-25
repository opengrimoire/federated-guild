<script lang="ts">
  import type { Desk } from "$lib/app/desk.svelte";
  import Page from "$lib/app/Page.svelte";
  import type { Group } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    desk: Desk;
  }

  const { desk }: Props = $props();

  const t = $derived(words.t.groups);
</script>

{#snippet names(label: string, list: readonly string[])}
  <dt class="text-text-2">{label}</dt>
  <dd class="max-sm:mb-3">
    <ul class="columns-[14rem] gap-x-8">
      {#each list as name, index (index)}<li class="break-inside-avoid wrap-break-word">{name}</li>{/each}
    </ul>
  </dd>
{/snippet}

{#snippet group({ name, server, is_administrator, membership, members, invited }: Group)}
  <section class="mt-8 first-of-type:mt-6">
    <h2 class="border-b border-rule-strong pb-1.5 text-section font-semibold wrap-break-word">{name}</h2>
    {#if is_administrator}<p class="mt-3">{t.administers}</p>{/if}
    {#if membership === "waiting"}<p class="mt-3">{t.waiting}</p>{/if}
    <dl class="mt-3 grid gap-x-8 sm:grid-cols-[8rem_1fr] sm:gap-y-3">
      {#if members.length > 0}{@render names(t.organizations, members)}{/if}
      {#if invited.length > 0}{@render names(t.invited, invited)}{/if}
      <dt class="text-text-2">{t.server}</dt>
      <dd class="break-all">{server}</dd>
    </dl>
  </section>
{/snippet}

<Page title={words.t.areas.groups} {desk}>
  {#each desk.groups as one (one.id)}
    {@render group(one)}
  {:else}
    <p class="mt-6">{t.none}</p>
  {/each}
</Page>
