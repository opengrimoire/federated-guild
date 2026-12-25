<script lang="ts">
  import Page from "$lib/app/Page.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { Group } from "$lib/backend";
  import CopyOffer from "$lib/copies/CopyOffer.svelte";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import Invitations from "./Invitations.svelte";
  import Start from "./Start.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.groups);
  const groups = $derived(app.desk.groups);
</script>

{#snippet term(label: string)}<dt class="text-text-2">{label}</dt>{/snippet}

{#snippet one(group: Group)}
  <section class="mt-8 first-of-type:mt-6">
    <h2 class="border-b border-rule-strong pb-1.5 text-section font-semibold wrap-break-word">
      {group.name}
    </h2>
    {#if group.membership === "waiting"}<p class="mt-3">{t.waiting}</p>{/if}
    {#if group.is_administrator}
      <p class="mt-3">{t.administers}</p>
    {/if}
    <dl class="mt-3 grid gap-x-8 sm:grid-cols-[8rem_1fr] sm:gap-y-3">
      {#if group.members.length > 0}
        {@render term(t.organizations)}
        <dd class="max-sm:mb-3">
          <ul class="columns-[14rem] gap-x-8">
            {#each group.members as name, index (index)}
              <li class="break-inside-avoid wrap-break-word">{name}</li>
            {/each}
          </ul>
        </dd>
      {/if}
      {#if group.is_administrator}
        {@render term(t.invitations)}
        <dd class="max-sm:mb-3"><Invitations {app} {group} /></dd>
      {/if}
      {@render term(t.server)}
      <dd class="break-all">{group.server}</dd>
    </dl>
  </section>
{/snippet}

{#snippet actions()}
  {#if groups.length > 0}
    <Button
      onclick={() => {
        app.open({ area: "groups", page: "join" });
      }}
    >
      {words.t.join.title}
    </Button>
    <Button
      onclick={() => {
        app.open({ area: "groups", page: "create" });
      }}
    >
      {words.t.create.title}
    </Button>
  {/if}
{/snippet}

<Page {app} title={words.t.areas.groups} {actions}>
  {#if groups.length === 0}
    <Start {app} />
  {:else}
    <CopyOffer {app} />
    {#each groups as group (group.id)}{@render one(group)}{/each}
  {/if}
</Page>
