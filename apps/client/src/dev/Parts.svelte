<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import X from "@lucide/svelte/icons/x";
  import type { Snippet } from "svelte";
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import Link from "$lib/parts/Link.svelte";
  import Menu from "$lib/parts/Menu.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Popover from "$lib/parts/Popover.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { tooltip } from "$lib/parts/tooltip";

  const LONG = "Gasto promedio de cada cliente por mes, tipo de tienda y zona de la ciudad";
  const fields = [
    { value: "sales", label: "Sales" },
    { value: "visits", label: "Visits" },
    { value: "spend", label: LONG },
  ] as const;
  const lengths = [
    { value: "months", label: "Months" },
    { value: "quarters", label: "Quarters" },
    { value: "years", label: "Years" },
  ] as const;

  let field = $state<(typeof fields)[number]["value"]>("sales");
  let length = $state<(typeof lengths)[number]["value"]>("months");
  let text = $state("");
  let pending = $state(false);
  let dialog = $state(false);
  let about = $state(false);
  let aboutButton = $state<HTMLButtonElement>();
  let last = $state("nothing");
</script>

{#snippet part(title: string, content: Snippet)}
  <section aria-label={title} class="grid gap-3 border-t border-rule pt-3 pb-8 sm:grid-cols-[10rem_1fr]">
    <h2 class="font-semibold">{title}</h2>
    <div class="flex min-w-0 flex-wrap items-start gap-4">{@render content()}</div>
  </section>
{/snippet}

<main class="mx-auto max-w-4xl p-6">
  <h1 class="mb-6 text-title font-semibold">Parts</h1>
  <p class="mb-4" data-testid="last">Last action: {last}</p>

  {#snippet buttons()}
    <Button kind="main" onclick={() => (last = "export")}>Export</Button>
    <Button onclick={() => (last = "plain")}>Try again</Button>
    <Button kind="quiet" onclick={() => (last = "quiet")}>Show all</Button>
    <Button disabled>Disabled</Button>
    <Button kind="main" disabled>Disabled</Button>
    <Button {pending} onclick={() => ((pending = true), (last = "pending"))}>Join</Button>
    <IconButton label="Close" icon={X} onclick={() => (last = "close")} />
    <IconButton label="Back" icon={ArrowLeft} disabled />
    <div class="w-40"><Button>{LONG}</Button></div>
  {/snippet}
  {@render part("Buttons", buttons)}

  {#snippet texts()}
    <TextField label="Search" placeholder="Name" bind:value={text} type="search" labelHidden />
    <TextField label="Price" bind:value={text} unit="MXN" note="As in the file." inputmode="decimal" />
    <TextField label="Price" value="12,x" unit="MXN" error="Write a number, for example 187.20." />
    <TextField label="Disabled" value="187.20" disabled />
  {/snippet}
  {@render part("Text fields", texts)}

  {#snippet choices()}
    <Select label="Field" options={fields} value={field} onselect={(value) => (field = value)} />
    <Select label="Disabled" options={fields} value="sales" onselect={() => undefined} disabled />
    <Segmented label="Periods" options={lengths} value={length} onselect={(value) => (length = value)} />
    <Segmented label="Disabled periods" options={lengths} value="years" onselect={() => undefined} disabled />
  {/snippet}
  {@render part("Choices", choices)}

  {#snippet surfaces()}
    <Menu
      label="Export"
      items={[
        { label: "CSV", onselect: () => (last = "csv") },
        { label: "Excel", onselect: () => (last = "excel") },
        { label: "Report", onselect: () => (last = "report"), unavailable: "Work in progress" },
      ]}
    />
    <Button
      attach={(element) => {
        aboutButton = element;
      }}
      aria-haspopup="dialog"
      aria-expanded={about}
      onclick={() => (about = !about)}
    >
      Spread
    </Button>
    {#if about && aboutButton}
      <Popover anchor={aboutButton} label="Spread" onclose={() => (about = false)}>
        <div class="max-w-80 p-2">
          Most organizations are inside this band.
          <Button kind="quiet">Inside</Button>
        </div>
      </Popover>
    {/if}
    <button type="button" class="text-text-3" aria-disabled="true" {@attach tooltip("Work in progress")}>
      Reports
    </button>
    <Button onclick={() => (dialog = true)}>Open the dialog</Button>
    {#if dialog}
      <Dialog title="Export 12 months" onclose={() => (dialog = false)}>
        <p class="mb-3">The file has the numbers of the table.</p>
        <Select label="Format" options={lengths} value={length} onselect={(value) => (length = value)} />
        {#snippet actions()}
          <Button onclick={() => (dialog = false)}>Cancel</Button>
          <Button kind="main" onclick={() => (dialog = false)}>Export</Button>
        {/snippet}
      </Dialog>
    {/if}
  {/snippet}
  {@render part("Surfaces", surfaces)}

  {#snippet notices()}
    <Notice>
      The server does not answer. The app tries again alone.
      {#snippet action()}<Button>Try again</Button>{/snippet}
    </Notice>
    <Link href="https://example.org/" onopen={(address) => (last = address)}>Source of the project</Link>
  {/snippet}
  {@render part("Notices and links", notices)}

  {#snippet shape()}
    <div class="w-full"><TableShape label="Preparing the study" rows={6} /></div>
  {/snippet}
  {@render part("Table shape", shape)}
</main>
