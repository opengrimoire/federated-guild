import { describe, expect, test } from "vitest";
import { axisOf, moveTo, runsOf, ticksThatFit } from "./chart";

describe("the axis", () => {
  test("starts at zero only when the zero costs little space", () => {
    expect(axisOf({ low: 120, high: 760 }).low).toBe(0);
    expect(axisOf({ low: 610, high: 760 }).low).toBeGreaterThan(500);
  });

  test("has round numbers around every number, also below zero", () => {
    for (const range of [
      { low: -3.4, high: 12.9 },
      { low: 0.012, high: 0.019 },
      { low: 1_204_000, high: 1_310_500 },
    ]) {
      const { low, high, ticks, decimals } = axisOf(range);
      expect(low).toBeLessThanOrEqual(range.low);
      expect(high).toBeGreaterThanOrEqual(range.high);
      expect(ticks.length).toBeGreaterThanOrEqual(3);
      expect(ticks.map((tick) => Number(tick.toFixed(decimals)))).toEqual(ticks);
    }
  });

  test("exists when all numbers are the same", () => {
    for (const same of [0, 5, -5]) {
      const { low, high } = axisOf({ low: same, high: same });
      expect(high).toBeGreaterThan(low);
    }
  });
});

test("the texts below the axis keep the newest period", () => {
  expect(ticksThatFit(12, 20, 55)).toEqual([2, 5, 8, 11]);
  expect(ticksThatFit(1, 0, 55)).toEqual([0]);
  expect(ticksThatFit(3, 100, 55)).toEqual([0, 1, 2]);
});

test("a gap splits a line, and a period alone stays alone", () => {
  const has = (value: number | undefined): boolean => value !== undefined;
  expect(runsOf([1, undefined, 3, 4, undefined], has)).toEqual([[0], [2, 3]]);
  expect(runsOf([undefined, 2], has)).toEqual([[1]]);
  expect(runsOf([], has)).toEqual([]);
});

test("the keys stay inside of the chart", () => {
  expect(moveTo("ArrowLeft", 0, 12)).toBe(0);
  expect(moveTo("ArrowRight", 11, 12)).toBe(11);
  expect(moveTo("Home", 5, 12)).toBe(0);
  expect(moveTo("End", 5, 12)).toBe(11);
  expect(moveTo("a", 5, 12)).toBeUndefined();
});
