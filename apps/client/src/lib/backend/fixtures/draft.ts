import type { DraftCheck, DraftProblem, StudyDraft, Template } from "../draft";

import { type PeriodUnit, periodsBetween, readPeriod } from "$lib/format/period";

/** The newest accepted period of each length. */
const NEWEST_PERIODS = { month: "2025-09", quarter: "2025-Q3", year: "2024" } satisfies Record<
  PeriodUnit,
  string
>;
/** Fewest organizations with data in a visible part. */
const MIN_ORGANIZATIONS = 5;

export function newDraft(template: Template): StudyDraft {
  const isOwn = template === "own";
  return {
    title: "",
    purpose: "",
    row: "day",
    first_period: "2024-10",
    last_period: NEWEST_PERIODS.month,
    measures: [
      {
        label: "",
        meaning: "",
        unit: isOwn ? "" : "MXN",
        decimals: isOwn ? 0 : 2,
        min: 0,
        max: isOwn ? 0 : 1_000_000,
        combine: "mean",
        commercial: !isOwn,
      },
    ],
    segments: [],
    min_group: 6,
    decision_days: 14,
    exchange_hours: 24,
  };
}

const LONGEST = 120;

/** The checks of the core that the images and tests need. */
export function checkDraft(draft: StudyDraft, members: number): DraftCheck {
  const isText = (text: string): boolean => text.trim() !== "" && text.length <= LONGEST;
  const problems: DraftProblem[] = [];
  if (!isText(draft.title)) problems.push({ place: "title", flaw: { kind: "text" } });
  if (!isText(draft.purpose)) problems.push({ place: "purpose", flaw: { kind: "text" } });
  if (draft.first_period > draft.last_period) problems.push({ place: "periods", flaw: { kind: "order" } });
  const newest = NEWEST_PERIODS[readPeriod(draft.last_period).unit];
  if (draft.last_period > newest) problems.push({ place: "periods", flaw: { kind: "too_recent" } });
  if (draft.min_group > members || draft.min_group < MIN_ORGANIZATIONS) {
    problems.push({ place: "group", flaw: { kind: "range", min: MIN_ORGANIZATIONS, max: members } });
  }
  draft.segments.forEach(({ label, levels }, segment) => {
    if (!isText(label)) problems.push({ place: "segment", segment, flaw: { kind: "text" } });
    if (levels.length < 2)
      problems.push({ place: "segment", segment, flaw: { kind: "count", min: 2, max: 60 } });
    const level = levels.findIndex((name, index) => levels.indexOf(name) !== index);
    if (level !== -1) problems.push({ place: "level", segment, level, flaw: { kind: "duplicate" } });
  });
  draft.measures.forEach(({ label, meaning, unit, min, max }, measure) => {
    if (![label, meaning, unit].every(isText)) {
      problems.push({ place: "measure", measure, flaw: { kind: "text" } });
    } else if (min >= max) problems.push({ place: "measure", measure, flaw: { kind: "bounds" } });
  });
  const levels = draft.segments.map((segment) => segment.levels.length);
  const periods = periodsBetween(draft.first_period, draft.last_period).length;
  return {
    problems,
    parts: levels.reduce((product, count) => product * count, periods * draft.measures.length),
    members,
    is_small: Math.min(members, draft.min_group) < 20,
    min_organizations: MIN_ORGANIZATIONS,
    newest,
  };
}
