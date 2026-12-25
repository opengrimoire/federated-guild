import type { Combine, DraftProblem, RowUnit, StudyDraft } from "$lib/backend";
import { changeUnit, movePeriod, type PeriodUnit, readPeriod } from "$lib/format/period";
import type { StudyTexts } from "$lib/texts/en";

/** Categories that a template has at most, which is what the core accepts. */
export const MOST_SEGMENTS = 3;

const NO_NUMBER = Number.NaN;

/** Reads a whole number that can have commas between its thousands. Another text gives `NaN`. */
export function wholeNumber(text: string): number {
  const compact = text.replaceAll(/\s/gu, "");
  return /^-?(?:\d{1,15}|\d{1,3}(?:,\d{3}){1,4})$/u.test(compact)
    ? Number(compact.replaceAll(",", ""))
    : NO_NUMBER;
}

/** Reads a number that counts something. */
function countOf(text: string): number {
  const value = wholeNumber(text);
  // The core reads a larger or negative number as a damaged message.
  return value >= 0 && value <= 1_000_000 ? value : NO_NUMBER;
}

/** Texts of the fields of a number to compare. */
export class MeasureForm {
  label = $state("");
  meaning = $state("");
  unit = $state("");
  decimals = $state(0);
  min = $state("");
  max = $state("");
  combine = $state<Combine>("mean");
  isCommercial = $state(true);
}

/** Texts of the fields of a list of categories. */
export class SegmentForm {
  label = $state("");
  /** One category in each line. */
  lines = $state("");

  readonly levels = $derived(
    this.lines
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== ""),
  );
}

/** A study while the administrator writes it. It keeps each field as the person wrote it. */
export class StudyForm {
  title = $state("");
  purpose = $state("");
  row = $state<RowUnit>("day");
  first = $state("");
  last = $state("");
  measures = $state<MeasureForm[]>([]);
  segments = $state<SegmentForm[]>([]);
  minGroup = $state("");
  decisionDays = $state("");
  exchangeHours = $state("");
  /** The person tried to propose it, so the empty fields are problems now. */
  isTried = $state(false);
  /** The periods have another length, so the end of the study can be too new. */
  #hasNewUnit = false;

  readonly periodUnit = $derived(readPeriod(this.last).unit);

  /** The study for the core, or nothing while a field for a number has another text. */
  readonly draft = $derived.by((): StudyDraft | undefined => {
    const measures = this.measures.map((measure) => ({
      label: measure.label,
      meaning: measure.meaning,
      unit: measure.unit,
      decimals: measure.decimals,
      min: wholeNumber(measure.min),
      max: wholeNumber(measure.max),
      combine: measure.combine,
      commercial: measure.isCommercial,
    }));
    const draft = {
      title: this.title,
      purpose: this.purpose,
      row: this.row,
      first_period: this.first,
      last_period: this.last,
      measures,
      segments: this.segments.map(({ label, levels }) => ({ label, levels })),
      min_group: countOf(this.minGroup),
      decision_days: countOf(this.decisionDays),
      exchange_hours: countOf(this.exchangeHours),
    };
    const numbers = [draft.min_group, draft.decision_days, draft.exchange_hours].concat(
      measures.flatMap(({ min, max }) => [min, max]),
    );
    return numbers.some(Number.isNaN) ? undefined : draft;
  });

  /** Fills the fields with the numbers of the core and the texts of the template. */
  constructor(draft: StudyDraft, texts?: StudyTexts) {
    this.title = texts?.title ?? "";
    this.purpose = texts?.purpose ?? "";
    this.row = draft.row;
    this.first = draft.first_period;
    this.last = draft.last_period;
    this.measures = draft.measures.map((measure) => {
      const form = new MeasureForm();
      form.label = texts?.label ?? "";
      form.meaning = texts?.meaning ?? "";
      form.unit = texts?.unit ?? "";
      form.decimals = measure.decimals;
      form.min = String(measure.min);
      form.max = String(measure.max);
      form.combine = measure.combine;
      form.isCommercial = measure.commercial;
      return form;
    });
    if (texts) this.addSegment(texts.category);
    this.minGroup = String(draft.min_group);
    this.decisionDays = String(draft.decision_days);
    this.exchangeHours = String(draft.exchange_hours);
  }

  addSegment(label = ""): void {
    const segment = new SegmentForm();
    segment.label = label;
    this.segments.push(segment);
  }

  /** Changes the length of the periods. The study keeps its time, except the end that is too new. */
  setPeriodUnit(unit: PeriodUnit): void {
    this.first = changeUnit(this.first, unit, "first");
    this.last = changeUnit(this.last, unit, "last");
    this.#hasNewUnit = true;
  }

  /** After a new length of the periods, moves the study back until its last period is old enough. */
  limitPeriods(newest: string): void {
    if (!this.#hasNewUnit || readPeriod(newest).unit !== this.periodUnit) return;
    this.#hasNewUnit = false;
    if (this.last > newest) this.last = newest;
    if (this.first > this.last) this.first = this.last;
  }

  /** Empty fields are only a problem after the person tried to propose the study. */
  shows(problem: DraftProblem): boolean {
    if (this.isTried) return true;
    if (problem.flaw.kind === "text") return false;
    return !(problem.flaw.kind === "count" && problem.place === "segment");
  }
}

/** Periods that the person can choose, from the newest one. */
export function choices(newest: string, chosen: readonly string[], years: number): string[] {
  const { unit } = readPeriod(newest);
  const list = [newest];
  const oldest = changeUnit(`${String(readPeriod(newest).year - years).padStart(4, "0")}-01`, unit, "first");
  while ((list.at(-1) ?? oldest) > oldest) list.push(movePeriod(list.at(-1) ?? oldest, -1));
  // A chosen period can be outside of the list, for example when the study needs an older end now.
  const others = chosen.filter((period) => readPeriod(period).unit === unit && !list.includes(period));
  return [...list, ...others.filter((period, index) => others.indexOf(period) === index)].sort().reverse();
}
