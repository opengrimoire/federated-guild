import { array, boolean, type Infer, integer, object, oneOf, string, tagged, variant } from "./schema";
import { combine, period, rowUnit } from "./study";
import { reason } from "./types";

export const TEMPLATES = ["income", "spend", "occupancy", "days", "own"] as const;
/** Where a new study starts from. */
export type Template = (typeof TEMPLATES)[number];

const measure = object({
  label: string,
  meaning: string,
  unit: string,
  decimals: integer,
  min: integer,
  max: integer,
  combine,
  commercial: boolean,
});
export type MeasureDraft = Infer<typeof measure>;

const segment = object({ label: string, levels: array(string) });
export type SegmentDraft = Infer<typeof segment>;

export const draft = object({
  title: string,
  purpose: string,
  row: rowUnit,
  first_period: period,
  last_period: period,
  measures: array(measure),
  segments: array(segment),
  min_group: integer,
  decision_days: integer,
  exchange_hours: integer,
});
/** A study that the administrator prepares. */
export type StudyDraft = Infer<typeof draft>;

const SIMPLE_FLAWS = [
  "text",
  "duplicate",
  "order",
  "bounds",
  "future",
  "too_recent",
  "too_large",
  "other",
] as const;

const flaw = tagged("kind", SIMPLE_FLAWS, {
  count: object({ kind: oneOf("count"), min: integer, max: integer }),
  range: object({ kind: oneOf("range"), min: integer, max: integer }),
  unsafe: object({ kind: oneOf("unsafe"), reason }),
});
/** What is wrong with a part of the draft. */
export type Flaw = Infer<typeof flaw>;

const simple = object({
  place: oneOf("title", "purpose", "periods", "group", "decision", "exchange", "study"),
  flaw,
});

const problem = variant("place", {
  title: simple,
  purpose: simple,
  periods: simple,
  group: simple,
  decision: simple,
  exchange: simple,
  study: simple,
  measure: object({ place: oneOf("measure"), measure: integer, flaw }),
  segment: object({ place: oneOf("segment"), segment: integer, flaw }),
  level: object({ place: oneOf("level"), segment: integer, level: integer, flaw }),
});
export type DraftProblem = Infer<typeof problem>;

export const draftCheck = object({
  problems: array(problem),
  parts: integer,
  members: integer,
  is_small: boolean,
  min_organizations: integer,
  newest: period,
});
/** What the core says about a draft. */
export type DraftCheck = Infer<typeof draftCheck>;
