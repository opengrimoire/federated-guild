<script lang="ts">
  import { tick } from "svelte";
  import type { Licenses, ShippedPackage } from "../../licenses";
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    onclose: () => void;
  }

  const { onclose }: Props = $props();

  let licenses = $state.raw<Licenses>();
  let isBroken = $state(false);
  /** Package whose texts show. Without one, the list shows. */
  let chosen = $state.raw<ShippedPackage>();
  let text = $state<HTMLElement>();
  let list = $state<HTMLElement>();

  const t = $derived(words.t.settings);
  const title = $derived(chosen ? [chosen.name, chosen.version].join(" ") : t.licenses);

  /** The texts are large, so they load only when the user wants them. */
  async function load(): Promise<void> {
    try {
      licenses = (await import("virtual:licenses")).default;
    } catch (error) {
      isBroken = true;
      console.error(error);
    }
  }

  async function choose(shipped: ShippedPackage): Promise<void> {
    chosen = shipped;
    await tick();
    text?.focus();
  }

  /** Goes back to the list, at the package that the user came from. */
  async function back(): Promise<void> {
    const place = licenses?.packages.findIndex((shipped) => shipped === chosen) ?? 0;
    chosen = undefined;
    await tick();
    const button = list?.querySelectorAll("button")[place];
    button?.scrollIntoView({ block: "center" });
    button?.focus();
  }

  void load();
</script>

<Dialog {title} {onclose}>
  {#if isBroken}
    <Notice>{t.noLicenses}</Notice>
  {:else if chosen}
    <!-- The keyboard scrolls the text when it has the focus. -->
    <div bind:this={text} tabindex="-1" class="outline-none">
      <p class="text-text-2">{chosen.license}</p>
      {#if chosen.address}<p class="break-all text-text-2">{chosen.address}</p>{/if}
      {#each chosen.texts as position (position)}
        <p lang="en" class="mt-4 wrap-break-word whitespace-pre-wrap">{licenses?.texts[position]}</p>
      {/each}
    </div>
  {:else if licenses}
    <ul bind:this={list}>
      {#each licenses.packages as shipped (shipped)}
        <li>
          <button
            type="button"
            class="flex min-h-control w-full items-baseline justify-between gap-4 rounded-control px-2 py-1 text-left hover:bg-hover"
            onclick={() => void choose(shipped)}
          >
            <span class="min-w-0 break-words">{shipped.name} {shipped.version}</span>
            <span class="text-right text-text-2">{shipped.license}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet actions()}
    {#if chosen}<Button onclick={() => void back()}>{words.t.back}</Button>{/if}
    <Button onclick={onclose}>{words.t.done}</Button>
  {/snippet}
</Dialog>
