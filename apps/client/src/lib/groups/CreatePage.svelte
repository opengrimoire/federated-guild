<script lang="ts">
  import { Action } from "$lib/app/action.svelte";
  import Page from "$lib/app/Page.svelte";
  import Problem from "$lib/app/Problem.svelte";
  import type { Shell } from "$lib/app/shell";
  import Button from "$lib/parts/Button.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence } from "$lib/texts/sentences";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();

  const t = $derived(words.t.create);
  const action = new Action();
  let server = $state("");
  let name = $state("");
  let organization = $state("");
  let code = $state("");

  const isComplete = $derived(server.trim() !== "" && name.trim() !== "");
  /** The address has its own field for its problem. */
  const badAddress = $derived(typeof action.problem === "object" && action.problem.code === "bad_address");

  async function create(): Promise<void> {
    const optional = (text: string): string | null => (text.trim() === "" ? null : text.trim());
    const group = {
      server: server.trim(),
      name: name.trim(),
      organization: optional(organization),
      code: optional(code),
    };
    if (await action.run(() => app.backend.createGroup(group))) app.finish({ area: "groups" });
  }
</script>

<Page {app} title={t.title} isStep>
  <form
    class="mt-6 grid max-w-md gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      if (isComplete) void create();
    }}
  >
    <TextField label={t.name} bind:value={name} />
    <TextField label={t.organization} note={t.organizationNote} bind:value={organization} />
    <TextField
      label={t.server}
      note={t.serverNote}
      error={badAddress && action.problem !== undefined ? faultSentence(action.problem, words) : undefined}
      inputmode="url"
      bind:value={server}
    />
    <TextField label={t.code} note={t.codeNote} bind:value={code} />
    <div class="grid justify-items-start gap-3">
      <Button kind="main" disabled={!isComplete} pending={action.isRunning} onclick={() => void create()}>
        {t.create}
      </Button>
      {#if !badAddress}<Problem fault={action.problem} />{/if}
    </div>
    <!-- Enter in a field sends the form only when it has this kind of button. -->
    <button type="submit" hidden aria-hidden="true" tabindex="-1"></button>
  </form>
</Page>
