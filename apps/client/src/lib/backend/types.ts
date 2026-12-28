import { array, boolean, type Infer, integer, nullable, object, oneOf, string, tagged, text } from "./schema";

// Each schema matches a type of `crates/guild-app`. A test reads the examples that the core writes in `contract.json`.

export const LANGUAGES = ["en", "es"] as const;
export type Language = (typeof LANGUAGES)[number];

export const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

/** Why an organization stopped to help with a study, or why two studies cannot be together. */
export const STOPS = [
  "person",
  "few_members_differ",
  "combination",
  "other_division",
  "other_numbers",
  "missing_record",
  "contradiction",
] as const;
export type Stop = (typeof STOPS)[number];

/** Why a study has no result. */
export const FAILURES = [
  "withdrawn",
  "not_started",
  "too_few_approvals",
  "too_few_members",
  "refused",
  "nothing_visible",
  "damaged",
] as const;
export type Failure = (typeof FAILURES)[number];

/** Problems that have only a name. */
export const SIMPLE_FAULTS = [
  "broken",
  "already_open",
  "folder",
  "keyring",
  "key_missing",
  "wrong_key",
  "storage",
  "damaged_data",
  "other_version",
  "not_a_copy",
  "wrong_copy_key",
  "has_groups",
  "file_access",
  "unknown_analysis",
  "unreachable",
  "untrusted",
  "setup",
  "bad_answer",
  "refused",
  "unknown_to_server",
  "unknown_invitation",
  "changed",
  "busy",
  "server_full",
  "server_fault",
  "damaged_invitation",
  "bad_address",
  "bad_name",
  "too_recent",
  "future",
  "unfit_study",
  "unfit_data",
  "unknown",
  "not_administrator",
  "full_group",
] as const;
export type SimpleFault = (typeof SIMPLE_FAULTS)[number];

/** An identifier of a group or a study. */
export const identifier = text(/^[0-9a-f]{64}$/u, "an identifier");
export const reason = oneOf(...STOPS);

/** Why a file cannot be read as a table. */
const readError = tagged(
  "kind",
  ["too_large", "not_a_table", "locked", "damaged", "wrong_encoding", "empty"],
  {
    unsupported: object({
      kind: oneOf("unsupported"),
      format: oneOf("binary_excel", "open_document", "web_page", "pdf"),
    }),
    open_quote: object({ kind: oneOf("open_quote"), line: integer }),
  },
);
export type ReadError = Infer<typeof readError>;

export const fault = tagged("code", SIMPLE_FAULTS, {
  changed_sources: object({ code: oneOf("changed_sources"), reason }),
  unsafe_group: object({ code: oneOf("unsafe_group"), reason }),
  file: object({ code: oneOf("file"), reason: readError }),
  too_few: object({ code: oneOf("too_few"), found: integer, required: integer }),
});
/** Why the core could not do something. */
export type Fault = Infer<typeof fault>;

/** Places of a study that need no more explanation. */
const SIMPLE_SITUATIONS = [
  "open",
  "proposed",
  "missed",
  "declined",
  "approved",
  "left_out",
  "elsewhere",
  "running",
  "done",
  "finished",
  "expired",
] as const;

const situation = tagged("state", SIMPLE_SITUATIONS, {
  stopped: object({ state: oneOf("stopped"), reason }),
  failed: object({ state: oneOf("failed"), reason: oneOf(...FAILURES) }),
});
/** Where a study is for the person in front of the app. */
export type Situation = Infer<typeof situation>;

const group = object({
  id: identifier,
  name: string,
  server: string,
  is_administrator: boolean,
  membership: oneOf("outside", "waiting", "member"),
  members: array(string),
  invited: array(string),
  answered: nullable(integer),
  fault: nullable(fault),
});
export type Group = Infer<typeof group>;

export const sum = oneOf("counts", "values");
export const attempt = oneOf("first", "second");

const work = object({
  sum,
  attempt,
  exchange: oneOf("share", "contribute", "confirm", "reveal"),
  end: integer,
});
/** How far the computers are, and when the step ends without the ones that are off. */
export type Work = Infer<typeof work>;

/** A month, a quarter or a year. */
export const period = text(/^\d{4}(?:-(?:0[1-9]|1[0-2]|Q[1-4]))?$/u, "a period");

export const studyLine = object({
  id: identifier,
  group: identifier,
  title: string,
  first_period: period,
  last_period: period,
  situation,
  deadline: integer,
  invited: integer,
  required: integer,
  approvals: nullable(integer),
  participants: nullable(integer),
  work: nullable(work),
  sent: nullable(integer),
  can_decide: boolean,
  can_stop: boolean,
  can_start: boolean,
  can_withdraw: boolean,
  fault: nullable(fault),
});
export type StudyLine = Infer<typeof studyLine>;

const copyState = object({ made: nullable(integer), studies_after: integer });
/** The last copy of the installation. */
export type CopyState = Infer<typeof copyState>;

export const overview = object({
  groups: array(group),
  studies: array(studyLine),
  copy: copyState,
  fault: nullable(fault),
});
/** Everything that the lists show. The core sends it again after each change. */
export type Overview = Infer<typeof overview>;

export const preferences = object({
  language: nullable(oneOf(...LANGUAGES)),
  theme: oneOf(...THEMES),
  zoom: integer,
  text_size: integer,
  motion: boolean,
  notifications: boolean,
  window: nullable(
    object({ x: integer, y: integer, width: integer, height: integer, is_maximized: boolean }),
  ),
});
export type Preferences = Infer<typeof preferences>;

export const about = object({ version: string, folder: string, key: oneOf("keyring", "file") });
export type About = Infer<typeof about>;

/** One choice of the person. */
export type Setting =
  { readonly name: "language"; readonly value: Language } | { readonly name: "theme"; readonly value: Theme };

export const invited = object({
  group: identifier,
  name: string,
  server: string,
  organization: string,
  membership: oneOf("outside", "waiting", "member"),
});
/** What an invitation says, before anybody joins. */
export type Invited = Infer<typeof invited>;

/** A group that the person wants to create. */
export interface NewGroup {
  readonly server: string;
  readonly name: string;
  /** Name of the own organization, when it takes part. */
  readonly organization: string | null;
  /** The code that some servers ask for. */
  readonly code: string | null;
}
