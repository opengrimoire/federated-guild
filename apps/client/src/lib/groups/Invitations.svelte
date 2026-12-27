<script lang="ts">
  import { Action } from "$lib/app/action.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { Group } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import CopyField from "$lib/parts/CopyField.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    app: Shell;
    group: Group;
  }

  const { app, group }: Props = $props();

  const t = $derived(words.t.invite);
  const action = new Action();
  let name = $state("");
  let shown = $state.raw<{ name: string; text: string }>();

  async function invite(): Promise<void> {
    const organization = name.trim();
    if (organization === "") return;
    await action.run(async () => {
      shown = { name: organization, text: await app.backend.invite(group.id, organization) };
      name = "";
    });
  }

  const show = (organization: string): Promise<boolean> =>
    action.run(async () => {
      shown = { name: organization, text: await app.backend.invitation(group.id, organization) };
    });
</script>

<form
  class="grid max-w-md gap-2"
  onsubmit={(event) => {
    event.preventDefault();
    void invite();
  }}
>
  <div class="flex items-end gap-2">
    <div class="min-w-0 flex-1"><TextField label={t.organization} bind:value={name} /></div>
    <Button disabled={name.trim() === ""} pending={action.isRunning} onclick={() => void invite()}>
      {t.invite}
    </Button>
  </div>
  <Problem fault={action.problem} />
</form>
{#if group.invited.length > 0}
  <h3 class="mt-4 text-text-2">{t.waiting}</h3>
  <ul class="max-w-md">
    {#each group.invited as organization, index (index)}
      <li class="flex items-center justify-between gap-4 border-b border-rule py-1">
        <span class="min-w-0 wrap-break-word">{organization}</span>
        <Button kind="quiet" onclick={() => void show(organization)}>
          {t.show}
          <span class="sr-only">{t.title(organization)}</span>
        </Button>
      </li>
    {/each}
  </ul>
{/if}

{#if shown}
  <Dialog title={t.title(shown.name)} onclose={() => (shown = undefined)}>
    <CopyField label={t.title(shown.name)} text={shown.text} />
    <p class="mt-4">{t.note(shown.name)}</p>
    {#snippet actions()}
      <Button kind="main" onclick={() => (shown = undefined)}>{words.t.done}</Button>
    {/snippet}
  </Dialog>
{/if}
