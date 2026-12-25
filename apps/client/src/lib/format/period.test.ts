import { expect, test } from "vitest";
import { changeUnit, movePeriod, periodsBetween } from "./period";

test("a period moves over the end of a year", () => {
  expect(movePeriod("2025-12", 1)).toBe("2026-01");
  expect(movePeriod("2025-01", -13)).toBe("2023-12");
  expect(movePeriod("2025-Q1", -1)).toBe("2024-Q4");
  expect(movePeriod("2025", 2)).toBe("2027");
});

test("another length keeps the whole time of the study", () => {
  expect(changeUnit("2025-05", "quarter", "first")).toBe("2025-Q2");
  expect(changeUnit("2025-Q2", "month", "first")).toBe("2025-04");
  expect(changeUnit("2025-Q2", "month", "last")).toBe("2025-06");
  expect(changeUnit("2025", "month", "last")).toBe("2025-12");
  expect(changeUnit("2025-05", "year", "last")).toBe("2025");
});

test("the list of periods has both ends", () => {
  expect(periodsBetween("2024-Q4", "2025-Q2")).toEqual(["2024-Q4", "2025-Q1", "2025-Q2"]);
  expect(periodsBetween("2025-02", "2025-01")).toEqual([]);
});
