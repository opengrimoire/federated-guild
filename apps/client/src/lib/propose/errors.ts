import type { DraftCheck, DraftProblem, Flaw } from "$lib/backend";
import type { Words } from "$lib/texts/index.svelte";
import { type MeasureForm, type StudyForm, wholeNumber } from "./form.svelte";

type Sentence = string | undefined;

interface MeasureErrors {
  readonly label: Sentence;
  readonly meaning: Sentence;
  readonly unit: Sentence;
  readonly min: Sentence;
  readonly max: Sentence;
}

interface SegmentErrors {
  readonly label: Sentence;
  readonly levels: Sentence;
}

/** What each field says about its own problem. */
export interface FormErrors {
  readonly title: Sentence;
  readonly purpose: Sentence;
  readonly periods: Sentence;
  readonly group: Sentence;
  readonly decision: Sentence;
  readonly exchange: Sentence;
  readonly measures: readonly MeasureErrors[];
  readonly segments: readonly SegmentErrors[];
  /** Problems of the study as a whole. */
  readonly study: readonly string[];
}

/** Letters of a wrong name that a sentence shows. */
const SHOWN = 40;

function textSentence(text: string, { t }: Words): string {
  return text.trim() === "" ? t.propose.flaws.empty : t.propose.flaws.text;
}

function flawSentence(flaw: Flaw, { t, format }: Words): string {
  const texts = t.propose.flaws;
  switch (flaw.kind) {
    case "range":
      return texts.range(format.count(flaw.min), format.count(flaw.max));
    case "count":
    case "too_large":
      return texts.too_large;
    case "unsafe":
      return t.stops[flaw.reason];
    case "future":
      return t.faults.future;
    case "too_recent":
      return t.faults.too_recent;
    default:
      return texts[flaw.kind];
  }
}

/** Places each problem beside the field where the person can solve it. */
export function errorsOf(form: StudyForm, check: DraftCheck | undefined, words: Words): FormErrors {
  const { t, format } = words;
  const texts = t.propose.flaws;
  const problems = (check?.problems ?? []).filter((problem) => form.shows(problem));

  const flawAt = (place: DraftProblem["place"]): Flaw | undefined =>
    problems.find((problem) => problem.place === place)?.flaw;
  const text = (place: "title" | "purpose", value: string): Sentence =>
    flawAt(place) && textSentence(value, words);
  const other = (place: DraftProblem["place"]): Sentence => {
    const flaw = flawAt(place);
    return flaw && flawSentence(flaw, words);
  };
  const count = (value: string, sentence: Sentence): Sentence =>
    wholeNumber(value) >= 0 ? sentence : texts.number;

  const measureErrors = (measure: MeasureForm, index: number): MeasureErrors => {
    const kinds = problems.flatMap((it) =>
      it.place === "measure" && it.measure === index ? [it.flaw.kind] : [],
    );
    // The core says that one of the texts is wrong. It is the empty one, or the longest one.
    const names = [measure.label, measure.meaning, measure.unit];
    const hasEmpty = names.some((name) => name.trim() === "");
    const longest = Math.max(...names.map((name) => name.length));
    const name = (value: string): Sentence => {
      const isWrong = hasEmpty ? value.trim() === "" : value.length === longest;
      return kinds.includes("text") && isWrong ? textSentence(value, words) : undefined;
    };
    const number = (value: string): Sentence => (Number.isNaN(wholeNumber(value)) ? texts.number : undefined);
    return {
      label: kinds.includes("duplicate") ? texts.duplicate : name(measure.label),
      meaning: name(measure.meaning),
      unit: name(measure.unit),
      min: number(measure.min),
      max: number(measure.max) ?? (kinds.includes("bounds") ? texts.bounds : undefined),
    };
  };

  const levelsError = (levels: readonly string[], index: number): Sentence => {
    const wrong = problems.find((it) => it.place === "level" && it.segment === index);
    if (wrong?.place === "level") {
      const name = (levels[wrong.level] ?? "").slice(0, SHOWN);
      return wrong.flaw.kind === "duplicate" ? texts.sameCategory(name) : texts.badCategory(name);
    }
    for (const it of problems) {
      if (it.place !== "segment" || it.segment !== index || it.flaw.kind !== "count") continue;
      return texts.categories(format.count(it.flaw.min), format.count(it.flaw.max));
    }
    return undefined;
  };

  const segmentLabelError = (label: string, index: number): Sentence => {
    const kinds = problems.flatMap((it) =>
      it.place === "segment" && it.segment === index ? [it.flaw.kind] : [],
    );
    if (kinds.includes("text")) return textSentence(label, words);
    return kinds.includes("duplicate") ? texts.duplicate : undefined;
  };

  // Without options there are no parts, so the number of parts is wrong only because of them.
  const hasBadOptions = (check?.problems ?? []).some(
    ({ place, flaw }) => place === "segment" && flaw.kind === "count",
  );
  const group = flawAt("group");
  const groupError =
    group?.kind === "range" && group.max < group.min
      ? texts.smallGroup(format.count(group.max), format.count(group.min))
      : other("group");

  return {
    title: text("title", form.title),
    purpose: text("purpose", form.purpose),
    periods: other("periods"),
    group: count(form.minGroup, groupError),
    decision: count(form.decisionDays, other("decision")),
    exchange: count(form.exchangeHours, other("exchange")),
    measures: form.measures.map(measureErrors),
    segments: form.segments.map(({ label, levels }, index) => ({
      label: segmentLabelError(label, index),
      levels: levelsError(levels, index),
    })),
    study: problems.flatMap((it) =>
      it.place === "study" && !(it.flaw.kind === "count" && hasBadOptions)
        ? [flawSentence(it.flaw, words)]
        : [],
    ),
  };
}
