<script lang="ts">
  import MenuIcon from "@lucide/svelte/icons/menu";
  import { type Snippet, tick } from "svelte";
  import { Desk } from "$lib/app/desk.svelte";
  import Navigation from "$lib/app/Navigation.svelte";
  import { Route, type View } from "$lib/app/route.svelte";
  import SettingsPage from "$lib/app/SettingsPage.svelte";
  import ClosingDialog from "$lib/app/ClosingDialog.svelte";
  import type { Shell } from "$lib/app/shell";
  import type { Backend } from "$lib/backend";
  import KeyDialog from "$lib/copies/KeyDialog.svelte";
  import FilePage from "$lib/file/FilePage.svelte";
  import CreatePage from "$lib/groups/CreatePage.svelte";
  import GroupsPage from "$lib/groups/GroupsPage.svelte";
  import JoinPage from "$lib/groups/JoinPage.svelte";
  import HistoryPage from "$lib/history/HistoryPage.svelte";
  import RecordPage from "$lib/history/RecordPage.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import { returnFocus } from "$lib/parts/layers";
  import Notice from "$lib/parts/Notice.svelte";
  import Popover from "$lib/parts/Popover.svelte";
  import ProposePage from "$lib/propose/ProposePage.svelte";
  import StudiesPage from "$lib/studies/StudiesPage.svelte";
  import StudyPage from "$lib/study/StudyPage.svelte";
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
  let copyKey = $state<string>();
  /** Whether the page of a study opens at what leaves this computer. */
  let isFromFile = $state(false);
  /** Draws the page again after a fault. */
  let redraw = $state.raw<() => void>();

  /** Larger text needs more room, so the layout changes earlier. */
  const zoom = $derived(
    width === 0 ? 1 : parseFloat(getComputedStyle(document.documentElement).fontSize) / USUAL_REM,
  );
  const hasNavigation = $derived(width >= NAVIGATION_FITS * zoom);

  /** Studies that wait for a decision, for a window where the navigation is hidden. */
  const undecided = $derived(
    desk.undecided === 0 ? undefined : words.t.areas.undecided(words.format.count(desk.undecided)),
  );

  // The menu would open again by itself when the window gets narrow later.
  $effect(() => {
    if (hasNavigation) isMenuOpen = false;
  });

  $effect(() => desk.watchClock());

  void desk.open();

  /** Finishes a change of the view. All views share one scrolling area. */
  async function settle(scroll: number): Promise<void> {
    redraw?.();
    redraw = undefined;
    await tick();
    if (!main) return;
    main.scrollTop = scroll;
    // The element that opened the view may be gone.
    returnFocus(main);
  }

  function open(view: View): void {
    isMenuOpen = false;
    isFromFile = false;
    if (route.open(view, main?.scrollTop)) void settle(0);
  }

  function back(): void {
    isMenuOpen = false;
    isFromFile = false;
    const scroll = route.back();
    if (scroll !== undefined) void settle(scroll);
  }

  function finish(view: View, place?: "leaving"): void {
    isFromFile = place === "leaving";
    route.finish(view);
    void settle(0);
  }

  // svelte-ignore state_referenced_locally
  const app: Shell = {
    backend,
    desk,
    open,
    finish,
    back,
    showCopyKey: (key) => (copyKey = key),
    forms: new Map(),
  };

  /** The first page of each area. The type does not let an area without a page. */
  const pages: Readonly<Record<View["area"], Snippet>> = $derived({ studies, groups, history, settings });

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

<svelte:window {onkeydown} {onmouseup} onfocus={() => void desk.look()} />

{#snippet navigation()}
  <Navigation view={route.view} undecided={desk.undecided} onopen={open} />
{/snippet}

{#snippet studies()}
  {#if !("page" in route.view) || route.view.area !== "studies"}
    <StudiesPage {app} />
  {:else if route.view.page === "study"}
    {#key route.view.study}<StudyPage {app} study={route.view.study} {isFromFile} />{/key}
  {:else}
    <FilePage {app} study={route.view.study} />
  {/if}
{/snippet}
{#snippet groups()}
  {#if !("page" in route.view) || route.view.area !== "groups"}
    <GroupsPage {app} />
  {:else if route.view.page === "join"}
    <JoinPage {app} />
  {:else if route.view.page === "propose"}
    {#key route.view.template}
      <ProposePage {app} group={route.view.group} template={route.view.template} />
    {/key}
  {:else}
    <CreatePage {app} />
  {/if}
{/snippet}
{#snippet history()}
  {#if !("page" in route.view) || route.view.area !== "history"}
    <HistoryPage {app} />
  {:else}
    {#key route.view.study}<RecordPage {app} study={route.view.study} />{/key}
  {/if}
{/snippet}
{#snippet settings()}<SettingsPage {app} />{/snippet}

<ClosingDialog {backend} />
{#if copyKey !== undefined}<KeyDialog {copyKey} onclose={() => (copyKey = undefined)} />{/if}

<div bind:clientWidth={width} class="flex h-dvh overflow-hidden bg-frame text-body text-text">
  {#if hasNavigation}
    <div class="w-44 shrink-0 overflow-y-auto">{@render navigation()}</div>
  {/if}
  <div class="flex min-w-0 flex-1 flex-col">
    {#if !hasNavigation}
      <header class="flex items-center gap-2 px-3 py-1">
        <IconButton
          label={undecided === undefined ? words.t.areas.menu : words.t.areas.menuWith(undecided)}
          icon={MenuIcon}
          aria-expanded={isMenuOpen}
          {@attach (button: HTMLButtonElement) => {
            menuButton = button;
          }}
          onclick={() => (isMenuOpen = !isMenuOpen)}
        />
        {#if undecided !== undefined}<span aria-hidden="true">{undecided}</span>{/if}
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
      <svelte:boundary onerror={(_, reset) => (redraw = reset)}>
        {@render pages[route.view.area]()}
        {#snippet failed()}<Notice>{words.t.otherFault}</Notice>{/snippet}
      </svelte:boundary>
    </main>
  </div>
</div>
