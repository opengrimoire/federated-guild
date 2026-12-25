<script lang="ts">
  import MenuIcon from "@lucide/svelte/icons/menu";
  import { tick } from "svelte";
  import { Desk } from "$lib/app/desk.svelte";
  import Navigation from "$lib/app/Navigation.svelte";
  import { Route, type View } from "$lib/app/route.svelte";
  import SettingsPage from "$lib/app/SettingsPage.svelte";
  import type { Backend } from "$lib/backend";
  import GroupsPage from "$lib/groups/GroupsPage.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import { returnFocus } from "$lib/parts/layers";
  import Popover from "$lib/parts/Popover.svelte";
  import StudiesPage from "$lib/studies/StudiesPage.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
  }

  const { backend }: Props = $props();

  /** Width from which the navigation has its own column, in pixels at the usual size of text. */
  const NAVIGATION_FITS = 900;
  /** Size of a `rem` that the width above expects, in pixels. */
  const USUAL_REM = 16;
  /** Button of a mouse that goes back. */
  const BACK_BUTTON = 3;

  const route = new Route();
  // The backend never changes while the app is open.
  // svelte-ignore state_referenced_locally
  const desk = new Desk(backend);

  let width = $state(0);
  let main = $state<HTMLElement>();
  let menuButton = $state<HTMLElement>();
  let isMenuOpen = $state(false);

  /** Larger text needs more room, so the layout changes earlier. */
  const zoom = $derived(
    width === 0 ? 1 : parseFloat(getComputedStyle(document.documentElement).fontSize) / USUAL_REM,
  );
  const hasNavigation = $derived(width >= NAVIGATION_FITS * zoom);

  // The menu would open again by itself when the window gets narrow later.
  $effect(() => {
    if (hasNavigation) isMenuOpen = false;
  });

  $effect(() => desk.watchClock());

  void desk.open();

  async function change(move: () => void): Promise<void> {
    isMenuOpen = false;
    move();
    await tick();
    // The element that opened the view may be gone.
    if (main) returnFocus(main);
  }

  const open = (view: View): void =>
    void change(() => {
      route.open(view);
    });

  const back = (): void =>
    void change(() => {
      route.back();
    });

  /** A dialog covers the page, so the keys of the page wait. */
  const isDialogOpen = (): boolean => document.querySelector("dialog[open]") !== null;

  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || isDialogOpen()) return;
    if (event.key !== "ArrowLeft" || !event.altKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    back();
  }

  function onmouseup(event: MouseEvent): void {
    if (event.button !== BACK_BUTTON || isDialogOpen()) return;
    event.preventDefault();
    back();
  }
</script>

<svelte:window {onkeydown} {onmouseup} />

{#snippet navigation()}
  <Navigation view={route.view} undecided={desk.undecided} onopen={open} />
{/snippet}

<div bind:clientWidth={width} class="flex h-dvh overflow-hidden bg-frame text-body text-text">
  {#if hasNavigation}
    <div class="w-44 shrink-0 overflow-y-auto">{@render navigation()}</div>
  {/if}
  <div class="flex min-w-0 flex-1 flex-col">
    {#if !hasNavigation}
      <header class="px-3 py-1">
        <IconButton
          label={words.t.areas.menu}
          icon={MenuIcon}
          aria-expanded={isMenuOpen}
          {@attach (button: HTMLButtonElement) => {
            menuButton = button;
          }}
          onclick={() => (isMenuOpen = !isMenuOpen)}
        />
      </header>
      {#if isMenuOpen && menuButton}
        <Popover anchor={menuButton} label={words.t.areas.menu} onclose={() => (isMenuOpen = false)}>
          <div class="w-44">{@render navigation()}</div>
        </Popover>
      {/if}
    {/if}
    <!-- The page scrolls here, so the keyboard needs to get here also when the page has no button. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <main
      bind:this={main}
      tabindex="0"
      class="min-h-0 flex-1 overflow-auto bg-surface px-6 py-4 -outline-offset-2"
    >
      {#if route.view.area === "studies"}
        <StudiesPage {desk} />
      {:else if route.view.area === "groups"}
        <GroupsPage {desk} />
      {:else}
        <SettingsPage {backend} />
      {/if}
    </main>
  </div>
</div>
