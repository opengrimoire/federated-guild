import { scaleLinear } from "d3-scale";
import { symbol, symbolCircle, symbolDiamond2 } from "d3-shape";

/** Area of a shape in square pixels. A circle has a radius of 4. */
const SHAPE_AREA = 50;

/** The group has a circle and the person has a diamond, so the color is not the only difference. */
export const SHAPES = {
  group: symbol(symbolCircle, SHAPE_AREA)() ?? "",
  own: symbol(symbolDiamond2, SHAPE_AREA)() ?? "",
} as const;

/** Where most organizations are. */
export interface Most {
  readonly low: number;
  readonly high: number;
}

/** One period of a chart. A period without a number is a gap. */
export interface ChartColumn {
  readonly key: string;
  /** Complete name of the period. */
  readonly name: string;
  /** Short name below the axis. */
  readonly tick: string;
  readonly own: number | undefined;
  readonly group: number | undefined;
  readonly most: Most | undefined;
  /** What the note of the pointer says about the group, for example how many organizations it has. */
  readonly note: string;
}

/** The vertical axis. */
export interface Axis {
  readonly low: number;
  readonly high: number;
  readonly ticks: readonly number[];
  /** Decimals that the ticks need. */
  readonly decimals: number;
}

/** A chart has about this many lines. */
const LINES = 4;

/** Finds an axis on round numbers. It starts at zero when the numbers are far from each other, because the zero then costs little space. */
export function axisOf({ low, high }: Most): Axis {
  let [least, most] = [low, high];
  if (least > 0 && least < most / 2) least = 0;
  if (most < 0 && most > least / 2) most = 0;
  if (least === most) [least, most] = [Math.min(0, least), Math.max(0, most) || 1];
  const scale = scaleLinear().domain([least, most]).nice(LINES);
  const ticks = scale.ticks(LINES);
  const [start = least, end = most] = scale.domain();
  const step = (ticks[1] ?? end) - (ticks[0] ?? start);
  const decimals = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  return { low: start, high: end, ticks, decimals };
}

/** Returns which of some places with the same distance keep their text, counted from the newest one. */
export function ticksThatFit(count: number, space: number, width: number): number[] {
  const every = count < 2 || space <= 0 ? 1 : Math.ceil(width / space);
  const kept: number[] = [];
  for (let index = count - 1; index >= 0; index -= every) kept.unshift(index);
  return kept;
}

/** Splits periods in runs without a gap. The app never joins the two sides of a gap. */
export function runsOf<T>(columns: readonly T[], has: (column: T) => boolean): number[][] {
  const runs: number[][] = [];
  let run: number[] = [];
  for (const [index, column] of columns.entries()) {
    if (has(column)) run.push(index);
    if (!has(column) || index === columns.length - 1) {
      if (run.length > 0) runs.push(run);
      run = [];
    }
  }
  return runs;
}

/** Returns the period where a key moves, or nothing when the key does not move. */
export function moveTo(key: string, from: number, count: number): number | undefined {
  const last = count - 1;
  switch (key) {
    case "ArrowLeft":
    case "ArrowDown":
      return Math.max(0, from - 1);
    case "ArrowRight":
    case "ArrowUp":
      return Math.min(last, from + 1);
    case "Home":
      return 0;
    case "End":
      return last;
    default:
      return undefined;
  }
}
