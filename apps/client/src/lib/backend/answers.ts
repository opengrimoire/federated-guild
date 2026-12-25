import { draft, draftCheck } from "./draft";
import { file } from "./file";
import { numbers, result, study } from "./study";
import { about, fault, invited, overview, preferences } from "./types";

/** What the core answers. The names are those of `contract.json`. */
export const ANSWERS = {
  overview,
  preferences,
  about,
  fault,
  invited,
  file,
  numbers,
  study,
  result,
  draft,
  draft_check: draftCheck,
};
