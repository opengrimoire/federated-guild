<script lang="ts">
  import { scaleLinear } from "d3-scale";
  import { area, line } from "d3-shape";
  import { words } from "$lib/texts/index.svelte";
  import { axisOf, type ChartColumn, moveTo, type Most, runsOf, SHAPES, ticksThatFit } from "./chart";
  import Mark from "./Mark.svelte";

  interface Props {
    /** What the chart shows, for a screen reader. */
    label: string;
    columns: readonly ChartColumn[];
    /** The lowest and the highest number of all charts that belong together. */
    range: Most;
    /** Name of the number of the group. */
    groupName: string;
    /** Writes a number of the chart. */
    show: (value: number) => string;
  }

  const { label, columns, range, groupName, show }: Props = $props();

  /** Space around the lines for the marks, in pixels. */
  const EDGE = { x: 16, y: 8 };
  /** Space between two texts, in pixels. */
  const BETWEEN = 12;
  /** Half of the width of the band of a period without neighbors, in pixels. */
  const ALONE = 8;

  let width = $state(0);
  let height = $state(0);
  let tickWidth = $state(0);
  let pointed = $state<number>();
  /** Where the keyboard is. It starts at the newest period. */
  let chosen = $state<number>();
  let hasKeyboard = $state(false);

  const t = $derived(words.t.result);
  const axis = $derived(axisOf(range));
  const y = $derived(
    scaleLinear()
      .domain([axis.low, axis.high])
      .range([height - EDGE.y, EDGE.y]),
  );
  const last = $derived(columns.length - 1);
  // One period alone stands in the middle.
  const x = $derived(
    scaleLinear()
      .domain(last > 0 ? [0, last] : [-1, 1])
      .range([EDGE.x, width - EDGE.x]),
  );
  const below = $derived(ticksThatFit(columns.length, x(1) - x(0), tickWidth + BETWEEN));
  const place = $derived(Math.min(chosen ?? last, last));
  const active = $derived(pointed ?? (hasKeyboard ? place : undefined));
  const longest = $derived(columns.reduce((one, { tick }) => (tick.length > one.length ? tick : one), ""));

  const pathOf = (series: "own" | "group"): string =>
    line<ChartColumn>()
      .defined((column) => column[series] !== undefined)
      .x((_, index) => x(index))
      .y((column) => y(column[series] ?? 0))([...columns]) ?? "";

  /** The band of one run. A period alone has a short one, because an area needs two places. */
  function bandOf(run: readonly number[]): string {
    const [first] = run;
    if (first === undefined) return "";
    const sides =
      run.length > 1
        ? run.map((column) => ({ at: x(column), most: columns[column]?.most }))
        : [-ALONE, ALONE].map((side) => ({ at: x(first) + side, most: columns[first]?.most }));
    return (
      area<(typeof sides)[number]>()
        .x(({ at }) => at)
        .y0(({ most }) => y(most?.low ?? 0))
        .y1(({ most }) => y(most?.high ?? 0))(sides) ?? ""
    );
  }

  const bands = $derived(runsOf(columns, ({ most }) => most !== undefined).map(bandOf));

  /** Everything that the chart knows about a period, in one sentence for a screen reader. */
  const spoken = $derived.by(() => {
    const column = columns[place];
    if (!column) return "";
    const { name, own, group, most, note } = column;
    return [
      name,
      own === undefined ? t.noOwnHere : `${t.you}: ${show(own)}`,
      ...(group === undefined ? [] : [`${groupName}: ${show(group)}`]),
      ...(most ? [`${t.most}: ${t.range(show(most.low), show(most.high))}`] : []),
      note,
    ].join(". ");
  });

  function point(event: PointerEvent & { currentTarget: HTMLElement }): void {
    const across = event.clientX - event.currentTarget.getBoundingClientRect().left;
    pointed = Math.max(0, Math.min(last, Math.round(x.invert(across))));
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const next = moveTo(event.key, place, columns.length);
    if (next === undefined) return;
    event.preventDefault();
    hasKeyboard = true;
    pointed = undefined;
    chosen = next;
  }
</script>

{#snippet dot(series: "own" | "group", column: number, isLarge: boolean)}
  {const value = $derived(columns[column]?.[series])}
  {#if value !== undefined}
    <!-- The ring separates the mark from the lines behind it. -->
    <path
      d={SHAPES[series]}
      transform="translate({x(column)} {y(value)}){isLarge ? ' scale(1.35)' : ''}"
      stroke-width="4"
      paint-order="stroke"
      class={["stroke-surface", series === "own" ? "fill-own" : "fill-group"]}
    />
  {/if}
{/snippet}

<div class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-1">
  <div aria-hidden="true" class="relative min-w-8 text-right text-note text-text-2 tabular-nums">
    {#each axis.ticks as tick (tick)}
      {const text = $derived(words.format.number(tick, axis.decimals))}
      <!-- The first one gives the column its width, and the second one stands beside its line. -->
      <span class="invisible block h-0">{text}</span>
      <span class="absolute right-0 -translate-y-1/2" style:top="{y(tick)}px">{text}</span>
    {/each}
  </div>
  <div
    bind:clientWidth={width}
    bind:clientHeight={height}
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-valuemin={1}
    aria-valuemax={columns.length}
    aria-valuenow={place + 1}
    aria-valuetext={spoken}
    class="relative h-44 touch-pan-y"
    onpointermove={point}
    onpointerleave={() => (pointed = undefined)}
    {onkeydown}
    onfocus={(event) => (hasKeyboard = event.currentTarget.matches(":focus-visible"))}
    onblur={() => (hasKeyboard = false)}
  >
    {#if width > 0}
      <svg {width} {height} aria-hidden="true" class="absolute inset-0 fill-none">
        {#each bands as band, index (index)}<path d={band} class="fill-group-soft" />{/each}
        {#each axis.ticks as tick (tick)}
          <line
            x1="0"
            x2={width}
            y1={y(tick)}
            y2={y(tick)}
            class={tick === 0 && axis.low < 0 ? "stroke-rule-strong" : "stroke-rule"}
          />
        {/each}
        {#if active !== undefined}
          <line x1={x(active)} x2={x(active)} y1="0" y2={height} class="stroke-rule-strong" />
        {/if}
        <g stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
          <path d={pathOf("group")} class="stroke-group" />
          <path d={pathOf("own")} class="stroke-own" />
        </g>
        {#each columns as { key }, column (key)}
          {@render dot("group", column, column === active)}
        {/each}
        {#each columns as { key }, column (key)}
          {@render dot("own", column, column === active)}
        {/each}
      </svg>
    {/if}
    {#if active !== undefined && columns[active]}
      {const column = $derived(columns[active])}
      {const isLeft = $derived(x(active) > width / 2)}
      <div
        aria-hidden="true"
        class="floating pointer-events-none absolute top-1 z-10 px-3 py-2 whitespace-nowrap tabular-nums"
        style:left={isLeft ? undefined : `${String(x(active) + BETWEEN)}px`}
        style:right={isLeft ? `${String(width - x(active) + BETWEEN)}px` : undefined}
      >
        <p class="text-note text-text-2">{column.name}</p>
        {#if column.own !== undefined}
          <p class="flex items-center gap-2">
            <Mark of="own" />
            <span class="font-semibold">{show(column.own)}</span>
            <span class="text-text-2">{t.you}</span>
          </p>
        {/if}
        {#if column.group !== undefined}
          <p class="flex items-center gap-2">
            <Mark of="group" />
            <span class="font-semibold">{show(column.group)}</span>
            <span class="text-text-2">{groupName}</span>
          </p>
        {/if}
        {#if column.most}
          <p class="flex items-center gap-2">
            <Mark of="most" />
            <span class="font-semibold">{t.range(show(column.most.low), show(column.most.high))}</span>
            <span class="text-text-2">{t.most}</span>
          </p>
        {/if}
        <p class="text-note text-text-2">{column.note}</p>
      </div>
    {/if}
  </div>
  <div class="relative col-start-2 h-6 text-note text-text-2 tabular-nums" aria-hidden="true">
    <span bind:clientWidth={tickWidth} class="invisible absolute whitespace-nowrap">{longest}</span>
    {#each below as column (column)}
      <span
        class={[
          "absolute top-1 whitespace-nowrap",
          column === last && last > 0 ? "right-0" : "-translate-x-1/2",
        ]}
        style:left={column === last && last > 0 ? undefined : `${String(x(column))}px`}
      >
        {columns[column]?.tick}
      </span>
    {/each}
  </div>
</div>
