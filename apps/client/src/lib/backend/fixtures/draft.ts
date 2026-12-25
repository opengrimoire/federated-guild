import type { DraftCheck, DraftProblem, StudyDraft, Template } from "../draft";

const NEWEST = "2025-09";

export function newDraft(template: Template): StudyDraft {
  const isOwn = template === "own";
  return {
    title: "",
    purpose: "",
    row: "day",
    first_period: "2024-10",
    last_period: NEWEST,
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
    min_group: 20,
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
  if (draft.last_period > NEWEST) problems.push({ place: "periods", flaw: { kind: "too_recent" } });
  if (draft.min_group > members) {
    problems.push({ place: "group", flaw: { kind: "count", min: 5, max: members } });
  }
  draft.measures.forEach(({ label, meaning, unit, min, max }, measure) => {
    if (![label, meaning, unit].every(isText)) {
      problems.push({ place: "measure", measure, flaw: { kind: "text" } });
    } else if (min >= max) problems.push({ place: "measure", measure, flaw: { kind: "bounds" } });
  });
  const levels = draft.segments.map((segment) => segment.levels.length);
  return {
    problems,
    parts: levels.reduce((product, count) => product * count, 12 * draft.measures.length),
    members,
    is_small: members < 20,
    newest: NEWEST,
  };
}
