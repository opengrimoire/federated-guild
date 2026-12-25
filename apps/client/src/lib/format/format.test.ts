import { expect, test } from "vitest";
import { Format } from "./format";

const english = new Format("en-US", "America/Mexico_City");
const spanish = new Format("es-MX", "America/Mexico_City");
/** 31 December 2026, 17:00 in Mexico City. */
const moment = Date.UTC(2026, 11, 31, 23) / 1000;
/** Some engines write a narrow space before the hour. */
const plain = (text: string): string => text.replace(/\s/gu, " ");

test("a moment has the day and the hour of the computer", () => {
  expect(plain(english.moment(moment))).toBe("December 31 at 5:00 PM");
  expect(plain(spanish.moment(moment))).toBe("31 de diciembre a las 5:00 p.m.");
  expect(plain(english.recordMoment(moment))).toBe("December 31, 2026 at 5:00 PM");
  expect(plain(spanish.recordMoment(moment))).toBe("31 de diciembre de 2026 a las 5:00 p.m.");
  expect(english.day(moment)).toBe("December 31, 2026");
  expect(spanish.day(moment)).toBe("31 de diciembre de 2026");
  expect(spanish.sortableDay(moment)).toBe("2026-12-31");
});

test("a distance has hours below two days and never promises more time than there is", () => {
  const distance = (seconds: number) => english.distance(moment, moment - seconds);
  expect(distance(3 * 24 * 3600 + 5000)).toBe("in 3 days");
  expect(distance(2 * 3600 - 1)).toBe("in 1 hour");
  expect(distance(90)).toBe("in 1 minute");
  expect(distance(59)).toBeUndefined();
  expect(spanish.distance(moment, moment - 26 * 3600)).toBe("dentro de 26 horas");
  expect(distance(49 * 3600)).toBe("in 2 days");
});

test("numbers and dates of a file keep their value in both languages", () => {
  expect(english.number(1234.5, 2)).toBe("1,234.50");
  expect(english.decimal("191.750")).toBe("191.750");
  expect(english.decimal("41")).toBe("41");
  // The time zone of the computer does not move the day.
  expect(english.date("2025-01-01")).toBe("January 1, 2025");
  expect(spanish.date("2025-12-31")).toBe("31 de diciembre de 2025");
  expect(spanish.list(["enero", "marzo", "mayo"])).toBe("enero, marzo y mayo");
});
