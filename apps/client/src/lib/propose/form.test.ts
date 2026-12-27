import { expect, test } from "vitest";
import { checkDraft, newDraft } from "$lib/backend/fixtures/draft";
import { en } from "$lib/texts/en";
import { words } from "$lib/texts/index.svelte";
import { errorsOf } from "./errors";
import { choices, StudyForm, wholeNumber } from "./form.svelte";

const MEMBERS = 6;

const spend = (): StudyForm => new StudyForm(newDraft("spend"), en.templates.spend.start);

test("a number can have commas only between its thousands", () => {
  expect(wholeNumber("1,250,000")).toBe(1_250_000);
  expect(wholeNumber(" -20 ")).toBe(-20);
  expect(wholeNumber("1,5")).toBeNaN();
  expect(wholeNumber("1.5")).toBeNaN();
  expect(wholeNumber("")).toBeNaN();
});

test("a template gives a study that only needs its categories", () => {
  const form = spend();
  const segment = form.segments[0];
  if (!form.draft || !segment) throw new Error("the template has no study");
  expect(errorsOf(form, checkDraft(form.draft, MEMBERS), words).segments).toEqual([
    { label: undefined, levels: undefined },
  ]);
  form.isTried = true;
  expect(errorsOf(form, checkDraft(form.draft, MEMBERS), words).segments[0]?.levels).toBe(
    "Write from 2 to 60 options.",
  );
  segment.lines = " Food \n\nCrafts\n";
  expect(form.draft.segments).toEqual([{ label: "Department", levels: ["Food", "Crafts"] }]);
  expect(checkDraft(form.draft, MEMBERS).problems).toEqual([]);
  segment.lines += "Food";
  expect(errorsOf(form, checkDraft(form.draft, MEMBERS), words).segments[0]?.levels).toBe(
    "“Food” is there twice.",
  );
});

test("a field with another text than a number stops the study and says so", () => {
  const form = spend();
  form.minGroup = "six";
  expect(form.draft).toBeUndefined();
  expect(errorsOf(form, undefined, words).group).toBe("Write a whole number.");
});

test("another length of the periods never leaves an end that is too new", () => {
  const form = spend();
  form.limitPeriods("2025-01");
  expect(form.last).toBe("2025-09");
  form.setPeriodUnit("year");
  expect([form.first, form.last]).toEqual(["2024", "2025"]);
  form.limitPeriods("2023");
  expect([form.first, form.last]).toEqual(["2023", "2023"]);
});

test("the list of periods begins with the newest one and has the chosen ones", () => {
  expect(choices("2025-Q1", ["2025-Q2", "2025-Q2"], 1)).toEqual([
    "2025-Q2",
    "2025-Q1",
    "2024-Q4",
    "2024-Q3",
    "2024-Q2",
    "2024-Q1",
  ]);
});
